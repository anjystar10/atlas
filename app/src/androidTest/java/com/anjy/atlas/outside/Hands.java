package com.anjy.atlas.outside;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.GestureDescription;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Path;
import android.os.Bundle;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;

/** Another app with accessibility access, told by HandOnDevice what to press. (Java: this process has no Kotlin library of its own.) */
public class Hands extends AccessibilityService {
    public static final String DO = "com.anjy.atlas.outside.HANDS", SAID = "com.anjy.atlas.outside.SAID";
    private final BroadcastReceiver told = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            String what = i.getStringExtra("what"), text = i.getStringExtra("text"), r = "not found";
            if ("back".equals(what)) r = "" + performGlobalAction(GLOBAL_ACTION_BACK);
            else if ("tap".equals(what)) {
                Path p = new Path(); p.moveTo(i.getFloatExtra("x", 0), i.getFloatExtra("y", 0));
                r = "" + dispatchGesture(new GestureDescription.Builder().addStroke(new GestureDescription.StrokeDescription(p, 0, 60)).build(), null, null);
            } else {
                AccessibilityNodeInfo n = find(getRootInActiveWindow(), text, "write".equals(what), 0);
                if (n != null && "write".equals(what)) { Bundle b = new Bundle(); b.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, i.getStringExtra("say")); r = "" + n.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, b); }
                else { while (n != null && !n.isClickable()) n = n.getParent(); if (n != null) r = "" + n.performAction(AccessibilityNodeInfo.ACTION_CLICK); }
            }
            sendBroadcast(new Intent(SAID).setPackage("com.anjy.atlas").putExtra("said", r));
        }
    };
    private AccessibilityNodeInfo find(AccessibilityNodeInfo n, String text, boolean field, int depth) {
        if (n == null || depth > 60) return null;
        if (field ? n.isEditable() : text.contentEquals(n.getText() == null ? "" : n.getText()) || text.contentEquals(n.getContentDescription() == null ? "" : n.getContentDescription())) return n;
        for (int k = 0; k < n.getChildCount(); k++) { AccessibilityNodeInfo r = find(n.getChild(k), text, field, depth + 1); if (r != null) return r; }
        return null;
    }
    @Override protected void onServiceConnected() { registerReceiver(told, new IntentFilter(DO), Context.RECEIVER_EXPORTED); }
    @Override public void onDestroy() { try { unregisterReceiver(told); } catch (Exception e) { /* never connected */ } super.onDestroy(); }
    @Override public void onAccessibilityEvent(AccessibilityEvent e) {}
    @Override public void onInterrupt() {}
}
