package org.freerealmsrevival.client;

import android.content.Context;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.List;

/** A screen over the game: a title, a text, what belongs to it and some buttons. */
abstract class Panel extends FrameLayout {
    /** Points of the widest column, and the narrowest window with something beside it. */
    private static final int COLUMN = 560, BESIDE = 640;

    private final TextView heading, detail;
    private final LinearLayout whole, column, extra, buttons;
    private final ScrollView scroll;

    Panel(Context context) {
        super(context);
        setBackground(Look.night(context));
        // No finger reaches the game below.
        setClickable(true);
        heading = text("", 26, Look.GOLD);
        heading.setTypeface(Typeface.create("sans-serif-black", Typeface.NORMAL));
        heading.setAccessibilityHeading(true);
        detail = text("", 16, Look.WORDS);
        extra = new LinearLayout(context);
        extra.setOrientation(LinearLayout.VERTICAL);
        buttons = new LinearLayout(context);
        column = new LinearLayout(context) {
            @Override
            protected void onMeasure(int width, int height) {
                int most = Math.min(MeasureSpec.getSize(width), px(COLUMN));
                super.onMeasure(MeasureSpec.makeMeasureSpec(most, MeasureSpec.EXACTLY), height);
            }
        };
        column.setOrientation(LinearLayout.VERTICAL);
        for (View part : new View[] {heading, detail, extra, buttons}) {
            var place = new LinearLayout.LayoutParams(-1, -2);
            place.topMargin = place.bottomMargin = px(8);
            column.addView(part, place);
        }
        whole = new LinearLayout(context);
        whole.setGravity(Gravity.CENTER);
        whole.setPadding(px(18), px(8), px(18), px(10));
        whole.setBackground(Look.panel(context));
        whole.addView(column, new LinearLayout.LayoutParams(-2, -2));
        // Large letters on a small phone need more room than there is.
        scroll = new ScrollView(context);
        scroll.setFillViewport(true);
        // The panel is as high as what it holds, in the middle of the screen.
        FrameLayout middle = new FrameLayout(context);
        middle.setPadding(px(12), px(8), px(12), px(8));
        middle.addView(whole, new LayoutParams(-2, -2, Gravity.CENTER));
        scroll.addView(middle, new LayoutParams(-1, -2));
        addView(scroll, new LayoutParams(-1, -1));
    }

    /** The system's back button. */
    abstract void back();

    /** The app is on the screen again, or no longer. */
    void onScreen(boolean on) {}

    final int px(float points) {
        return Math.round(points * getResources().getDisplayMetrics().density);
    }

    /** What this device is called in a sentence. */
    final String device() {
        return getResources().getConfiguration().smallestScreenWidthDp >= 600 ? "tablet" : "phone";
    }

    final TextView text(String words, int size, int color) {
        TextView text = new TextView(getContext());
        text.setText(words);
        text.setTextSize(size);
        text.setTextColor(color);
        text.setGravity(Gravity.CENTER);
        return text;
    }

    final Button button(String title, boolean main, Runnable act) {
        Button button = new Button(getContext());
        button.setText(title);
        Look.style(button, main);
        button.setOnClickListener(view -> act.run());
        return button;
    }

    final void words(String title, String text) {
        if (!title.contentEquals(heading.getText())) {
            heading.setText(title);
            setAccessibilityPaneTitle(title);
        }
        if (!text.contentEquals(detail.getText())) detail.setText(text);
        detail.setVisibility(text.isEmpty() ? GONE : VISIBLE);
    }

    /**
     * Everything on the screen, replaced at once. The buttons work after `pause` milliseconds: the second
     * tap of a double tap on the last screen must not press what is now in the same place.
     */
    final void show(String title, String text, List<View> views, View beside, int pause, Button... actions) {
        words(title, text);
        extra.removeAllViews();
        for (View view : views) extra.addView(view, new LinearLayout.LayoutParams(-1, -2));
        extra.setVisibility(views.isEmpty() ? GONE : VISIBLE);
        buttons.removeAllViews();
        for (Button action : actions) {
            var place = new LinearLayout.LayoutParams(0, -1, 1);
            place.leftMargin = place.rightMargin = px(6);
            buttons.addView(action, place);
            if (pause > 0) {
                action.setEnabled(false);
                postDelayed(() -> action.setEnabled(true), pause);
            }
        }
        while (whole.getChildCount() > 1) whole.removeViewAt(1);
        if (beside != null) whole.addView(beside);
        turn(getWidth());
        scroll.scrollTo(0, 0);
    }

    /** Beside each other, or below in a narrow window. */
    private void turn(int width) {
        boolean two = whole.getChildCount() > 1 && width >= px(BESIDE);
        whole.setOrientation(two ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        var place = (LinearLayout.LayoutParams) column.getLayoutParams();
        place.width = two ? 0 : ViewGroup.LayoutParams.WRAP_CONTENT;
        place.weight = two ? 1 : 0;
        column.setLayoutParams(place);
    }

    @Override
    protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
        super.onSizeChanged(width, height, oldWidth, oldHeight);
        // Not in the middle of a layout.
        post(() -> turn(width));
    }
}
