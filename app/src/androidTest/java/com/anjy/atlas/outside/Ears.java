package com.anjy.atlas.outside;

import android.app.Notification;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;

/** Another app that may read notifications, told by HandOnDevice which button of Atlas's to press. */
public class Ears extends NotificationListenerService {
    public static final String DO = "com.anjy.atlas.outside.EARS";
    private final BroadcastReceiver told = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            String r = "not found";
            for (StatusBarNotification s : getActiveNotifications()) if (s.getPackageName().equals("com.anjy.atlas") && s.getNotification().actions != null)
                for (Notification.Action a : s.getNotification().actions) if (i.getStringExtra("text").contentEquals(a.title)) try { a.actionIntent.send(); r = "true"; } catch (Exception e) { r = "" + e; }
            sendBroadcast(new Intent(Hands.SAID).setPackage("com.anjy.atlas").putExtra("said", r));
        }
    };
    @Override public void onListenerConnected() { registerReceiver(told, new IntentFilter(DO), Context.RECEIVER_EXPORTED); }
}
