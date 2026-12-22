//! The trigger watcher: schedules fire once per slot, the first look at a mailbox or a price only sets the baseline,
//! one event never starts two missions (de-duplication and the cloud claim), a paused bot ignores its triggers, and
//! the watcher's next deadline comes from the triggers themselves (nothing watched: no deadline at all).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::needless_pass_by_value)]

mod common;
use atlas_agents::crew::Crew;
use atlas_agents::host::{BoxFuture, Device, Disk, MemDisk};
use atlas_agents::trigrun::{TrigRun, Watch};
use common::*;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct FakeWatch {
    mail: Mutex<Vec<Value>>,
    price: Mutex<String>,
    claims: Mutex<Vec<String>>,
    deny: bool,
    looks: AtomicUsize,
}

impl Watch for FakeWatch {
    fn mail_list(&self, _folder: String) -> BoxFuture<'_, Result<Vec<Value>, String>> {
        self.looks.fetch_add(1, Ordering::SeqCst);
        let m = self.mail.lock().unwrap().clone();
        Box::pin(async move { Ok(m) })
    }
    fn quote(&self, _symbol: String, _account: String) -> BoxFuture<'_, Result<String, String>> {
        let p = self.price.lock().unwrap().clone();
        Box::pin(async move { Ok(p) })
    }
    fn claim(&self, key: String) -> BoxFuture<'_, Option<bool>> {
        let deny = self.deny;
        let mut c = self.claims.lock().unwrap();
        let again = c.contains(&key);
        c.push(key);
        Box::pin(async move { Some(!deny && !again) })
    }
}

fn bot(id: &str, triggers: Value) -> Value {
    json!({ "id": id, "name": id, "state": "active", "home": "any", "triggers": triggers, "budget": {"callsPerDay": 0} })
}

fn setup(device: Device, bots: Vec<Value>) -> (World, Crew, Arc<TrigRun>) {
    let f = Fake::new(device, |_| turn(vec![]));
    *f.bots.lock().unwrap() = bots;
    let w = world(f, Arc::new(MemDisk::new()), false);
    let tr = Arc::new(TrigRun::new(device, w.disk.clone(), w.clock.clone(), "com.anjy.atlas"));
    let crew = Crew::new(w.engine.clone(), Some(tr.clone()));
    (w, crew, tr)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_schedule_fires_once_per_slot_even_after_a_long_sleep() {
    let b = bot(
        "sp-news",
        json!([{ "id": "t1", "type": "schedule", "config": { "schedule": {"kind": "interval", "everyMin": 60}, "goal": "Read the news" } }]),
    );
    let (w, crew, tr) = setup(Device::Pc, vec![b]);
    let watch = FakeWatch::default();
    // the engine isn't started (init), so missions stay queued where the test can see them
    assert!(tr.tick(&crew, &watch).await.is_empty(), "the first look only sets the next slot");
    let next = tr.next_at("sp-news", "t1").unwrap();
    assert_eq!(next % 3_600_000, 0, "slots sit on a fixed grid, so both devices agree");
    assert_eq!(tr.next_due(&crew.bots()), Some(next));
    w.clock.0.store(next + 5 * 3_600_000, Ordering::SeqCst);
    let fired = tr.tick(&crew, &watch).await;
    assert_eq!(fired.len(), 1, "five missed slots are one run, not five");
    assert_eq!(fired[0].goal, "Read the news");
    assert_eq!(fired[0].source["type"], "routine");
    assert_eq!(fired[0].bot.as_deref(), Some("sp-news"));
    assert!(fired[0].details.contains("What happened: Scheduled run (Every hour)"), "{}", fired[0].details);
    assert!(tr.tick(&crew, &watch).await.is_empty());
    let saved: Value = serde_json::from_str(&w.disk.read("triggers-state.json").unwrap().unwrap()).unwrap();
    assert!(saved["trig"]["sp-news|t1"]["st"]["nextAt"].as_i64().unwrap() > next);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn new_mail_fires_once_and_the_first_look_is_only_a_baseline() {
    let b = bot("sp-inbox", json!([{ "id": "m", "type": "email", "config": { "from": "bank" } }]));
    let (w, crew, tr) = setup(Device::Pc, vec![b]);
    let watch = FakeWatch::default();
    *watch.mail.lock().unwrap() =
        vec![json!({"uid": 5, "id": "INBOX:5", "from": "My Bank", "subject": "old", "unread": true})];
    assert!(tr.tick(&crew, &watch).await.is_empty(), "no flood of old mail");
    watch
        .mail
        .lock()
        .unwrap()
        .push(json!({"uid": 6, "id": "INBOX:6", "from": "My Bank", "subject": "Statement", "unread": true}));
    watch
        .mail
        .lock()
        .unwrap()
        .push(json!({"uid": 7, "id": "INBOX:7", "from": "Shop", "subject": "Sale", "unread": true}));
    assert!(tr.tick(&crew, &watch).await.is_empty(), "email is looked at every 2 minutes, not every pass");
    assert_eq!(watch.looks.load(Ordering::SeqCst), 1);
    w.clock.0.fetch_add(120_000, Ordering::SeqCst);
    let fired = tr.tick(&crew, &watch).await;
    assert_eq!(fired.len(), 1, "only the bank's mail matches");
    assert!(fired[0].details.contains("New email from My Bank: Statement"));
    assert_eq!(watch.claims.lock().unwrap().len(), 1, "it was claimed in the cloud first");
    w.clock.0.fetch_add(120_000, Ordering::SeqCst);
    assert!(tr.tick(&crew, &watch).await.is_empty(), "the same mail never fires twice");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn when_the_other_device_claimed_it_this_one_does_nothing() {
    let b = bot("sp-t", json!([{ "id": "p", "type": "price", "config": { "symbol": "BTCUSDT", "above": 100 } }]));
    let (w, crew, tr) = setup(Device::Phone, vec![b]);
    let watch = FakeWatch { deny: true, ..FakeWatch::default() };
    *watch.price.lock().unwrap() = "BTCUSDT bid 90, ask 91, last 90".into();
    assert!(tr.tick(&crew, &watch).await.is_empty());
    *watch.price.lock().unwrap() = "BTCUSDT bid 120, ask 121, last 120".into();
    w.clock.0.fetch_add(60_000, Ordering::SeqCst);
    assert!(tr.tick(&crew, &watch).await.is_empty(), "the other device runs it");
    assert_eq!(watch.claims.lock().unwrap()[0], "trig:sp-t|p|above:100");
    assert!(w.engine.jobs().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_paused_bot_ignores_its_triggers_and_nothing_watched_means_no_deadline() {
    let mut b = bot(
        "sp-x",
        json!([{ "id": "t", "type": "schedule", "config": { "schedule": {"kind": "interval", "everyMin": 5} } }]),
    );
    b["state"] = json!("paused");
    let (_w, crew, tr) = setup(Device::Pc, vec![b]);
    let watch = FakeWatch::default();
    assert!(tr.tick(&crew, &watch).await.is_empty());
    assert_eq!(tr.next_due(&crew.bots()), None, "no trigger watched: the watcher sleeps until told");
    assert_eq!(tr.next_wake(&crew.bots()), None);
    let home_phone = json!({ "id": "sp-p", "state": "active", "home": "phone", "triggers": [{ "id": "t", "type": "email", "config": {} }] });
    assert!(tr.watched(&[home_phone], None).is_empty(), "a phone-only bot isn't watched on the PC");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_notifications_fire_as_they_come_but_never_from_atlas_itself() {
    let b = bot(
        "sp-n",
        json!([{ "id": "n", "type": "notification", "config": { "app": "whatsapp", "contains": "urgent" } }]),
    );
    let (_w, crew, tr) = setup(Device::Phone, vec![b]);
    let watch = FakeWatch::default();
    let n = json!({"pkg": "com.whatsapp", "app": "WhatsApp", "title": "Mum", "text": "urgent: call me"});
    assert_eq!(tr.notification(&crew, &watch, &n).await.len(), 1);
    assert!(tr.notification(&crew, &watch, &n).await.is_empty(), "the same notification again within the hour");
    let own = json!({"pkg": "com.anjy.atlas", "app": "Atlas", "title": "x", "text": "urgent"});
    assert!(tr.notification(&crew, &watch, &own).await.is_empty());
    assert!(tr.wants(&crew.bots(), "notification"));
    assert!(!tr.wants(&crew.bots(), "app"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_watcher_sleeps_until_a_deadline_or_a_nudge() {
    let b = bot(
        "sp-news",
        json!([{ "id": "t1", "type": "schedule", "config": { "schedule": {"kind": "interval", "everyMin": 60} } }]),
    );
    let (_w, crew, tr) = setup(Device::Pc, vec![b]);
    let watch: Arc<dyn Watch> = Arc::new(FakeWatch::default());
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    let task = tokio::spawn(tr.clone().run(crew.clone(), watch, rx));
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(tr.next_at("sp-news", "t1").is_some(), "the first look happened at once");
    tx.send(()).await.unwrap();
    drop(tx);
    tokio::time::timeout(std::time::Duration::from_secs(5), task).await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_schedule_that_isnt_set_sets_no_deadline() {
    let b = bot("sp-e", json!([{ "id": "t", "type": "schedule", "config": { "schedule": null } }]));
    let (_w, crew, tr) = setup(Device::Pc, vec![b]);
    tr.tick(&crew, &FakeWatch::default()).await;
    assert_eq!(tr.next_due(&crew.bots()), None);
}
