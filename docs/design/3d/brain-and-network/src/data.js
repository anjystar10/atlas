// ---------------------------------------------------------------- the made-up sample, shaped like what Atlas really keeps. Nobody here is real.
const KIND=[
 {n:'Memories',one:'Memory',p:'Things you asked Atlas to remember.',c:[.56,.20,1.]},
 {n:'Chats',one:'Chat',p:'Conversations you have had with Atlas.',c:[.04,.52,1.]},
 {n:'Reminders',one:'Reminder',p:'What you asked to be told about, and when.',c:[1.,.10,.34]},
 {n:'Bots',one:'Bot',p:'Your helpers, and every job they are on.',c:[.0,.86,.74]},
 {n:'Trades',one:'Trade',p:'Every buy and sell in the practice account. No real money.',c:[.06,.90,.26]},
 {n:'Apps',one:'App',p:'Services you connected, and what each may do.',c:[1.,.27,.05]},
 {n:'Files',one:'File',p:'Documents and pictures Atlas can open for you.',c:[.56,.92,.10]},
 {n:'People',one:'Person',p:'People you talk about. Only what you told Atlas.',c:[1.,.16,.80]},
 {n:'The Log',one:'Log entry',p:'Everything Atlas did, line by line. Nothing is left out.',c:[.62,.74,.95]}];
const TOPIC=`Lisbon trip
p Maren, travel friend|Tomas, runs the guesthouse
m The Lisbon trip is 14 to 19 March|Prefers window seats on flights|The guesthouse is in Alfama, up the steep street|Passport runs out in June|Maren books trains, you book flights|Wants one evening with live fado
c Plan the Lisbon trip|Cheapest flights in March|What to pack for Lisbon|Tram 28 or walking?|Is the passport still valid?
r Check in for the flight, 13 March, 9:00 AM|Renew the passport, Friday, 10:00 AM|Pay the guesthouse, 1 March, noon
f Lisbon itinerary.pdf|Boarding pass.pdf|Guesthouse booking.pdf|Alfama map.png|Packing list.txt
j Travel bot:Watch the flight price:Browser|Travel bot:Find trains to Sintra:Maps|Travel bot:Check the weather in Lisbon:Weather
Kitchen repair
p Odell, plumber|Priya, landlord
m The kitchen tap drips when it is cold|Odell is free on weekday mornings|The water shuts off under the sink|Priya pays for repairs over $80|Tiles are the matte green ones|The oven light is broken too
c Why is the tap dripping?|Write to the landlord about the tap|Compare three kitchen taps|How to shut off the water|What the repair should cost
r Odell comes at 8:30, Tuesday, 8:15 AM|Send Priya the receipt, Wednesday, 5:00 PM|Measure the sink, Saturday, 11:00 AM
f Tap receipt.pdf|Kitchen photo 1.jpg|Kitchen photo 2.jpg|Letter to Priya.docx|Oven manual.pdf
j Inbox bot:Sort letters about the flat:Email|Inbox bot:Draft a reply to Priya:Email|Research bot:Compare kitchen taps:Browser
New laptop
p Ines, knows laptops|Bram, sells his old one
m The laptop budget is $1,000|Needs a battery that lasts all day|The old laptop's fan is loud|Wants at least 16 GB of memory|A matte screen is better by the window|Ines says to wait for the spring sale
c Which laptop should I buy?|Is the Swift 16 any good?|Move files to a new laptop|Sell the old laptop|Why is my fan so loud?
r Spring sale starts, 20 March, 8:00 AM|Back up the old laptop, Sunday, 4:00 PM|Ask Bram about his price, Thursday, 6:00 PM
f Laptop comparison.xlsx|Swift 16 review.pdf|Warranty terms.pdf|Backup list.txt|Old laptop photos.zip
j Research bot:Compare battery life:Browser|Price watcher:Watch the Swift 16 price:Browser|Backup bot:Copy the old laptop:Drive
Studio
p Ada, shares the studio|Kofi, front desk
m The studio opens at nine|Ada prefers email to calls|The spare key is with Kofi|Rent is due on the first|The Wi-Fi code is on the blue card|Ada works late on Thursdays
c Rewrite the studio rules|Split the studio rent|Email Ada about Thursday|Ideas for the back wall|Quiet hours, yes or no?
r Pay the studio rent, 1 March, 9:00 AM|Meet Ada, Thursday, 3:00 PM|Return the spare key, Monday, 10:00 AM
f Studio lease.pdf|Floor plan.png|Rent split.xlsx|Studio rules.docx|Back wall sketch.png
j Inbox bot:Email Ada about Thursday:Email|Calendar bot:Find a time with Ada:Calendar|Inbox bot:File the rent receipt:Drive
Birthday dinner
p Lior, turns 30|Noor, baker
m Lior's birthday is 4 May|Lior is allergic to peanuts|Noor makes the lemon cake|The table is for ten|Lior likes the corner table|Dinner is a surprise, so no group chat
c Plan a surprise dinner|Gift ideas for Lior|A short birthday speech|Peanut-free desserts|Who is coming on 4 May?
r Order the lemon cake, 28 April, noon|Book the corner table, Saturday, 1:00 PM|Buy Lior's gift, 30 April, 5:00 PM
f Guest list.xlsx|Speech draft.docx|Cake order.pdf|Table plan.png|Gift ideas.txt
j Research bot:Find restaurants with a corner table:Maps|Calendar bot:Hold 4 May in the calendar:Calendar|Inbox bot:Count the replies:Email
Practice trading
p Sana, trades too|Emil, wrote the course
m Never risk more than $200 in one order|Stop for the day after losing $40|Only trade BTC and ETH for now|Practice first, real money later|Write down why, before every trade|No trading after 10 PM
c Explain a stop-loss simply|Why did ETH drop today?|Review last week's trades|What is slippage?|Is this a good entry?
r Review the week, Sunday, 6:00 PM|Check the open trades, Today, 8:00 PM|Read lesson four, Friday, 7:00 PM
f Trading rules.txt|Week 11 review.pdf|Course notes.docx|BTC chart.png|Practice results.xlsx
j Trading bot:Follow BTC:Exchange|Trading bot:Follow ETH:Exchange|Trading bot:Write the daily review:Notes
Garden
p Wren, next door|Hugo, garden shop
m Tomatoes go out after the last frost|The shady corner stays wet|Wren waters when you are away|The compost is ready in April|Basil died twice, buy it grown|The hose leaks at the tap
c When do I plant tomatoes?|What grows in shade?|Why are the leaves yellow?|Plan the raised bed|Keep slugs away
r Water the seedlings, Every day, 7:30 AM|Turn the compost, Saturday, 9:00 AM|Buy grown basil, 10 April, 11:00 AM
f Garden plan.png|Seed list.txt|Raised bed cuts.pdf|Yellow leaf.jpg|Frost dates.pdf
j Garden bot:Watch for frost:Weather|Garden bot:Keep the watering list:Notes|Research bot:Find shade plants:Browser
Running
p Jonas, running partner|Dr Vale, physio
m Runs on Tuesday and Saturday|The left knee hurts after 8 km|Jonas is faster on hills|Shoes have done 600 km|Dr Vale said to stretch the calf|The race is on 24 May
c Build a 10 km plan|Why does my knee hurt?|Stretch routine for calves|Which running shoes?|How did this week go?
r Stretch the calf, Every day, 9:00 PM|Run with Jonas, Saturday, 8:00 AM|See Dr Vale, 3 April, 2:30 PM
f 10 km plan.pdf|Race ticket.pdf|Knee exercises.pdf|Run history.csv|Course map.png
j Fitness bot:Add up the week's runs:Health|Fitness bot:Move a run when it rains:Weather|Calendar bot:Book Dr Vale:Calendar
Portfolio site
p Elif, designer|Casper, first client
m The site should load in one second|Elif picked the dark theme|Casper wants a price list|The domain renews in August|Show five projects, not fifteen|The contact form goes to email
c Write the about page|Name the five projects|Fix the contact form|What should I charge?|Make the page faster
r Send Elif the photos, Monday, 4:00 PM|Renew the domain, 2 August, 9:00 AM|Call Casper, Wednesday, 1:00 PM
f About page.docx|Site mock-up.png|Price list.pdf|Project photos.zip|Fonts and colours.txt
j Site bot:Check the site is up:Website|Site bot:Test the contact form:Website|Research bot:See what others charge:Browser
Bills
p Greta, accountant|Milo, energy company
m Invoices go out on the last Friday|Greta needs receipts by the 5th|The electricity bill comes every two months|Keep receipts for six years|The phone plan is $18 a month|Tax papers are in the grey folder
c Explain this electricity bill|Write an invoice|Which receipts does Greta need?|Can I pay less for my phone?|What is due this month?
r Electricity bill, Tomorrow, 9:00 AM|Send receipts to Greta, 5 March, 5:00 PM|Send the invoices, Friday, 3:00 PM
f Electricity bill.pdf|Invoice 014.pdf|Invoice 015.pdf|Receipts March.zip|Budget.xlsx
j Bills bot:Read new bills:Email|Bills bot:Warn about a big bill:Bank, view only|Bills bot:Prepare the invoices:Sheets
Spanish
p Paloma, teacher|Theo, study partner
m Spanish lesson is on Monday at six|Learns best with short stories|Mixes up ser and estar|Paloma corrects by voice note|Knows about 900 words|Theo is one lesson ahead
c Practise ordering food|Ser or estar?|A story with easy words|Correct my homework|Ten verbs for travel
r Spanish lesson, Monday, 6:00 PM|Homework for Paloma, Sunday, 8:00 PM|Learn ten words, Every day, 8:30 AM
f Verb table.pdf|Homework 9.docx|Short story 3.pdf|Word list.csv|Paloma's notes.pdf
j Language bot:Pick ten words a day:Notes|Language bot:Make a quiz:Notes|Calendar bot:Move the lesson:Calendar
Car
p Rafa, mechanic|Yuki, insurance
m The car service is due at 60,000 km|Rafa is cheaper than the dealer|Winter tyres are in the cellar|Parking permit runs out in July|Front left tyre loses air|Insurance renews on 11 June
c What does this warning light mean?|Is the service quote fair?|Compare car insurance|When to change the tyres|Write to the insurance
r Car service, 18 April, 8:00 AM|Change the tyres, 6 April, 10:00 AM|Renew the permit, 1 July, 9:00 AM
f Service quote.pdf|Insurance policy.pdf|Parking permit.pdf|Warning light.jpg|Tyre sizes.txt
j Research bot:Compare insurance prices:Browser|Bills bot:Check the service quote:Files on this PC|Calendar bot:Book the service:Calendar
Cooking
p Nadia, cooks on Fridays|Oskar, vegetarian
m Oskar does not eat meat|Friday is dinner at Nadia's|The oven runs 10 degrees hot|Loves anything with lime|The good knife needs sharpening|Shops for food on Saturday
c Dinner for four, no meat|What can I cook with lentils?|Fix a salty soup|A week of easy lunches|Bread that needs no kneading
r Buy limes, Today, 5:30 PM|Dinner at Nadia's, Friday, 7:00 PM|Sharpen the knife, Saturday, 3:00 PM
f Lentil soup.txt|Week of lunches.pdf|Shopping list.txt|Bread recipe.pdf|Nadia's curry.jpg
j Kitchen bot:Write the shopping list:Notes|Kitchen bot:Plan the week's lunches:Calendar|Kitchen bot:Watch food prices:Browser
Music
p Dario, plays drums|Fleur, sings
m Practice is in Dario's garage|Fleur sings lower than the record|Rehearse on Wednesday|The small amp buzzes|Play the slow song last|Loves quiet piano at night
c Chords for the slow song|Why does my amp buzz?|Write a second verse|A set list for June|Music to work to
r Rehearsal, Wednesday, 7:30 PM|Buy guitar strings, Tuesday, 12:30 PM|Send Fleur the lyrics, Tonight, 9:00 PM
f Set list.txt|Slow song demo.mp3|Lyrics, second verse.docx|Amp manual.pdf|June poster.png
j Music bot:Make a rehearsal playlist:Music|Calendar bot:Find a free Wednesday:Calendar|Music bot:Transpose the slow song:Files on this PC
Home
p Sol, neighbour with a key|Agnes, building manager
m Recycling goes out on Wednesday|Sol has a spare key|The heating is loud at 6 AM|The smoke alarm needs a 9V battery|Agnes answers faster by text|Guests sleep in the small room
c Make a cleaning plan|Why is the heating loud?|A note for the guests|Which bulbs do I need?|Move the sofa, does it fit?
r Take the bins out, Today, 9:30 PM|Change the alarm battery, Sunday, 2:00 PM|Text Agnes, Tomorrow, 10:00 AM
f House rules.pdf|Room sizes.txt|Heating manual.pdf|Guest note.docx|Sofa photo.jpg
j Home bot:Turn the lights off at midnight:Smart home|Home bot:Lower the heating at night:Smart home|Home bot:Remind about the bins:Notes
Reading
p Imke, book club|Tariq, lends books
m Book club meets on the last Sunday|Stopped at chapter nine|Likes stories about the sea|Tariq wants his book back|Reads twenty pages a night|Imke picks the next book
c Sum up chapters one to nine|Books like the last one|Questions for book club|Who is the narrator?|Find a quote about the sea
r Book club, 30 March, 5:00 PM|Return Tariq's book, Saturday, noon|Read twenty pages, Every day, 10:00 PM
f Book club questions.docx|Reading list.txt|Quotes.txt|Chapter notes.pdf|Library card.png
j Research bot:Find books about the sea:Browser|Language bot:Look up hard words:Notes|Calendar bot:Set the club date:Calendar`;
const NODE=[],LINK=[];let USED=[],GOLDN=0;
{const by=new Map(),D=dice(41),pick=a=>a[Math.floor(D.r()*a.length)];
 const INV={Because:'Reason for','Came from':'Led to',About:'Comes up in','Written in':'Has a note of',Used:'Used in','Asked in':'Led to','Rings in':'Rings for','Kept in':'Keeps','Job of':'Does',Uses:'Used by',Reads:'Read by',Knows:'Used by','Started by':'Started','Placed by':'Placed','Rule checked':'Checked for','Sent to':'Received','Counted in':'Counts','Wrote down':'Written in'},add=(k,t,s='',o={})=>{const id=NODE.length;NODE.push({id,k,t:t.replace(/'/g,'’'),s,L:[],...o});by.set(k+t,id);return id},link=(a,b,w)=>{if(a===b||a==null||b==null||NODE[a].L.some(l=>l[0]===b))return;NODE[a].L.push([b,w]);NODE[b].L.push([a,INV[w]||w]);LINK.push([a,b])};
 const app=n=>by.get(5+n)??add(5,n,'Connected app'),bot=n=>by.get(3+n)??add(3,n,'Bot',{big:1}),all={m:[],c:[],r:[],f:[],j:[]};
 // a link says why only when the two really share a word; otherwise it says they belong together
 const STOP=new Set('the and for with from that this what when which who why how does your you are not out one off its his her all into over than before after every good make need find like some still'.split(' ')),ws=s=>new Set(s.toLowerCase().replace(/[^a-z0-9 ]/g,' ').split(' ').filter(w=>w.length>2&&!STOP.has(w)).map(w=>w.replace(/(ing|es|s|e)$/,''))),tie=(a,list,why,i,must)=>{const A=ws(NODE[a].t);let b=-1,v=0;list.forEach(x=>{const B=ws(NODE[x].t);let c=0;for(const w of A)if(B.has(w))c++;if(c>v&&x!==a){v=c;b=x}});if(b>=0)link(a,b,why);else if(must)link(a,list[i%list.length],'Same topic')};
 let cur=null,T=[];for(const l of TOPIC.split('\n')){if(!/^[pmcrfj] /.test(l)){T.push(cur={n:l});continue}cur[l[0]]=l.slice(2).split('|')}
 const ago=['Today','Yesterday','2 days ago','3 days ago','5 days ago','Last week','2 weeks ago','Last month'];
 for(const t of T){const p=t.p.map(x=>{const[a,...b]=x.split(', ');return add(7,a,b.join(', ').replace(/^./,c=>c.toUpperCase()),{topic:t.n})}),c=t.c.map((x,i)=>add(1,x,ago[(i*2+t.n.length)%8],{topic:t.n})),m=t.m.map((x,i)=>add(0,x,'Saved '+ago[(i*3+t.n.length)%8].toLowerCase(),{topic:t.n})),
   r=t.r.map(x=>{const q=x.split(', ');return add(2,q[0],q.slice(1).join(', '),{topic:t.n})}),f=t.f.map((x,i)=>add(6,x,ago[(i+t.n.length)%8],{topic:t.n}));
  const named=(id,txt)=>p.forEach(q=>{if(txt.includes(NODE[q].t.replace('Dr ','')))link(id,q,'About')});
  m.forEach((id,i)=>{tie(id,c,'Came from',i,1);named(id,t.m[i]);tie(id,f,'Written in',i+1,i%2===0);if(i%3===1)link(id,c[(i+2)%5],'Same topic')});c.forEach((id,i)=>{named(id,t.c[i]);tie(id,f,'Used',i,1);if(i%2===0)link(id,p[i>>1&1],'Same topic')});
  r.forEach((id,i)=>{named(id,t.r[i]);tie(id,m,'Because',i*2+1,1);tie(id,c,'Asked in',i+1,1);tie(id,f,'Goes with',i,0);link(id,app(i%2?'Clock':'Calendar'),'Rings in')});f.forEach((id,i)=>{named(id,t.f[i]);link(id,app(/jpg|png/.test(NODE[id].t)?'Photos':/xls|csv/.test(NODE[id].t)?'Sheets':i%2?'Drive':'Files on this PC'),'Kept in')});
  const j=t.j.map((x,i)=>{const[b,w,a]=x.split(':'),id=add(3,w,['Working now','Done today','Waits for tomorrow'][(i+t.n.length)%3],{job:1,topic:t.n});link(id,bot(b),'Job of');link(id,app(a),'Uses');named(id,w);tie(id,f,'Reads',i*2+1,1);tie(id,c,'Started by',i,i===0);tie(id,m,'Knows',i,0);return id});
  Object.assign(all,{});for(const[k,v]of Object.entries({m,c,r,f,j}))all[k].push(...v)}
 for(const n of['Messages','Contacts','Translate','News','Tasks','Podcasts','Camera','Web search'])add(5,n,'Connected app');
 // practice trades: small, inside the limits, each with its reason
 const tb=by.get('3Trading bot'),ex=by.get('5Exchange'),why=['0Never risk more than $200 in one order','0Only trade BTC and ETH for now','0Write down why, before every trade','0Stop for the day after losing $40'].map(k=>by.get(k)),fj=[by.get('3Follow BTC'),by.get('3Follow ETH')];
 for(let i=0;i<54;i++){const e=i%5===1||i%5===3,b=D.r()<.55,u=20+Math.floor(D.r()*17)*10,g=Math.round((D.r()-.42)*18),id=add(4,`${b?'Buy':'Sell'} ${e?'ETH':'BTC'}, $${u}`,`Practice, ${1+i%28} March. ${g>=0?'Up':'Down'} $${Math.abs(g)}`,{topic:'Practice trading',v:u/180,up:g>=0});link(id,fj[+e],'Placed by');link(id,why[i%4],'Rule checked');if(i%6===0)link(id,ex,'Sent to');if(i%7===0)link(id,by.get('6Practice results.xlsx'),'Counted in')}
 // the Log: one line for something Atlas really did in this sample
 const verb={0:'Remembered: ',2:'Set a reminder: ',3:'Ran a job: ',4:'Practice order: ',6:'Opened '};const src=[...all.j,...all.f.filter((_,i)=>i%4===0),...all.m.filter((_,i)=>i%6===2),...all.r.filter((_,i)=>i%5===1)];
 src.forEach((s,i)=>{const n=NODE[s],h=7+i*5%14,id=add(8,verb[n.k]+n.t,`${ago[i%6]}, ${h%12||12}:${String(i*7%60).padStart(2,'0')} ${h<12?'AM':'PM'}`,{topic:n.topic});link(id,s,'Wrote down');if(i%4===0)link(id,app(['Email','Notes','Browser','Weather'][i/4%4]),'Used')});
 const G=(k,t)=>by.get(k+t);
 // the question in the demo, in the order Atlas looks things up. Every one of these is really in the sample above
 USED=[[0,[G(0,'The Lisbon trip is 14 to 19 March'),G(0,'Passport runs out in June'),G(0,'Maren books trains, you book flights')],'Looking through memories'],[1,[G(1,'Is the passport still valid?'),G(1,'Plan the Lisbon trip')],'Reading two chats'],[7,[G(7,'Maren')],'Who is going with you'],[6,[G(6,'Lisbon itinerary.pdf'),G(6,'Boarding pass.pdf')],'Opening two files'],[2,[G(2,'Renew the passport'),G(2,'Pay the guesthouse'),G(2,'Check in for the flight')],'Checking reminders'],[5,[G(5,'Calendar')],'Checking the calendar']];
 GOLDN=G(3,'Email Ada about Thursday');}
