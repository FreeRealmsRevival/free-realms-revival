package org.freerealmsrevival.client;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.graphics.drawable.RippleDrawable;
import android.view.Gravity;
import android.widget.Button;
import java.io.File;

/**
 * The look of the game's own screens for the ones that are shown before it: the game's pictures are not
 * there yet, so all of this is drawn here. The iPhone's is `Look.swift`.
 */
final class Look {
    static final int GOLD = 0xFFFFD959, WORDS = 0xF2E0F0FF, WHITE = 0xFFFFFFFF;

    /** The game's own letters, once its files are on the device; until then thick ones of the system. */
    private static Typeface letters;

    private Look() {}

    /** Look for them in a folder with the game's files, if there is one. */
    static void read(File game) {
        File file = new File(game, "client/UI/Resource/Fonts/FreeRealms.ttf");
        if (letters != null || game == null || !file.canRead()) return;
        Typeface found = Typeface.createFromFile(file);
        if (found != null && !found.equals(Typeface.DEFAULT)) letters = found;
    }

    /** For titles and buttons. */
    static Typeface thick() {
        return letters != null ? letters : Typeface.create("sans-serif-black", Typeface.NORMAL);
    }

    /** For what is read rather than looked at. */
    static Typeface plain() {
        return letters != null ? letters : Typeface.DEFAULT;
    }

    /** Green goes on with what the player came for; the others are light brown. */
    static void style(Button button, boolean main) {
        Context context = button.getContext();
        button.setAllCaps(false);
        button.setTypeface(thick());
        button.setTextSize(16);
        button.setTextColor(main ? WHITE : 0xFF3D2612);
        if (main) button.setShadowLayer(px(context, 1.5f), 0, px(context, 1), 0x8C000000);
        button.setStateListAnimator(null);
        var ground = box(context, 10, 1.5f, main ? 0xFF1F3D1A : 0xFF4D331F, main ? 0xFF80BD14 : 0xFFEDD4A8, main ? 0xFF458005 : 0xFFB89161);
        var shine = box(context, 7, 0, 0, 0x73FFFFFF, 0x14FFFFFF);
        var both = new LayerDrawable(new Drawable[] {ground, shine});
        int edge = px(context, 3);
        both.setLayerInset(1, edge, edge, edge, 0);
        both.setLayerHeight(1, px(context, 17));
        both.setLayerGravity(1, Gravity.TOP | Gravity.FILL_HORIZONTAL);
        button.setBackground(new RippleDrawable(ColorStateList.valueOf(0x40000000), both, null));
        button.setPadding(px(context, 10), px(context, 10), px(context, 10), px(context, 12));
        button.setMinHeight(px(context, 46));
    }

    static Drawable night(Context context) {
        return box(context, 0, 0, 0, 0xFF263D63, 0xFF0D1729);
    }

    static Drawable panel(Context context) {
        return box(context, 14, 2, 0xFF85ABDB, 0xFF4A6199, 0xFF364A75);
    }

    static Drawable row(Context context) {
        return box(context, 10, 1, 0xFF85ABDB, 0xFF173059, 0xFF173059);
    }

    /** What the player writes in. */
    static Drawable line(Context context) {
        return box(context, 8, 1.5f, WHITE, 0xFF03050D, 0xFF03050D);
    }

    private static GradientDrawable box(Context context, int corner, float rim, int edge, int top, int bottom) {
        var box = new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, new int[] {top, bottom});
        box.setCornerRadius(px(context, corner));
        if (rim > 0) box.setStroke(px(context, rim), edge);
        return box;
    }

    private static int px(Context context, float points) {
        return Math.round(points * context.getResources().getDisplayMetrics().density);
    }
}
