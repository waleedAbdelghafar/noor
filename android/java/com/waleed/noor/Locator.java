package com.waleed.noor;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Looper;

/**
 * One location fix, only when the user asks for it: nearest-city detection.
 * Nothing runs in the background and no location history is kept.
 */
public final class Locator {
    public static final String PREFS = "noor";
    private static final String KEY_FIX = "fix";
    private static final String KEY_AT = "fix_at";
    private static boolean started = false;

    private Locator() {}

    public static boolean hasPermission(Context ctx) {
        if (Build.VERSION.SDK_INT < 23) return true;
        return ctx.checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION)
                        == PackageManager.PERMISSION_GRANTED
                || ctx.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION)
                        == PackageManager.PERMISSION_GRANTED;
    }

    /** Ask for the permission; the caller polls hasPermission() and then calls start(). */
    public static void request(Activity act) {
        if (hasPermission(act)) {
            start(act);
            return;
        }
        try {
            act.requestPermissions(new String[] {
                    Manifest.permission.ACCESS_COARSE_LOCATION,
                    Manifest.permission.ACCESS_FINE_LOCATION}, 41);
        } catch (Throwable ignored) {
        }
    }

    /** Take one fix (last known if it is fresh, otherwise a single update). */
    public static void start(final Context ctx) {
        if (!hasPermission(ctx) || started) return;
        started = true;
        clear(ctx);
        final LocationManager lm = (LocationManager) ctx.getSystemService(Context.LOCATION_SERVICE);
        if (lm == null) {
            started = false;
            return;
        }
        Location best = null;
        for (String p : new String[] {LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER}) {
            try {
                Location l = lm.getLastKnownLocation(p);
                if (l != null && (best == null || l.getTime() > best.getTime())) best = l;
            } catch (Throwable ignored) {
            }
        }
        if (best != null && System.currentTimeMillis() - best.getTime() < 10 * 60 * 1000L) {
            store(ctx, best);
            started = false;
            return;
        }
        final LocationListener listener = new LocationListener() {
            @Override
            public void onLocationChanged(Location l) {
                if (l == null) return;
                store(ctx, l);
                started = false;
                try {
                    lm.removeUpdates(this);
                } catch (Throwable ignored) {
                }
            }

            @Override
            public void onStatusChanged(String provider, int status, Bundle extras) {}

            @Override
            public void onProviderEnabled(String provider) {}

            @Override
            public void onProviderDisabled(String provider) {}
        };
        try {
            if (lm.isProviderEnabled(LocationManager.NETWORK_PROVIDER)) {
                lm.requestLocationUpdates(LocationManager.NETWORK_PROVIDER, 0L, 0f, listener, Looper.getMainLooper());
            }
        } catch (Throwable ignored) {
        }
        try {
            if (lm.isProviderEnabled(LocationManager.GPS_PROVIDER)) {
                lm.requestLocationUpdates(LocationManager.GPS_PROVIDER, 0L, 0f, listener, Looper.getMainLooper());
            }
        } catch (Throwable ignored) {
        }
        // give up quietly after 30 seconds
        new android.os.Handler(Looper.getMainLooper()).postDelayed(() -> {
            try {
                lm.removeUpdates(listener);
            } catch (Throwable ignored) {
            }
            started = false;
        }, 30_000L);
    }

    private static void store(Context ctx, Location l) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        sp.edit()
                .putString(KEY_FIX, l.getLatitude() + "," + l.getLongitude())
                .putLong(KEY_AT, System.currentTimeMillis())
                .apply();
    }

    /** "lat,lon", or "" when there is no fix yet. */
    public static String fix(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        return sp.getString(KEY_FIX, "");
    }

    public static void clear(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        sp.edit().remove(KEY_FIX).remove(KEY_AT).apply();
    }
}
