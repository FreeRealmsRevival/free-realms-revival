package org.freerealmsrevival.client;

import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.text.InputType;
import android.text.format.DateUtils;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The first screen of a player without a world, and later the way to move their world to and from their PC
 * and to go back to an earlier one. The solo server is stopped for as long as it shows. As
 * `ios/FreeRealms/World.swift`.
 */
final class WorldView extends Panel {
    /** (R) A transfer goes on this long after the app left the screen, in milliseconds. */
    private static final int AWAY = 15_000;
    /** The answers of `Native.answer`. */
    private static final int YES = 0, MINE = 1, THEIRS = 2, PEOPLE = 3;

    private final GameActivity activity;
    private final Game game;
    /** There is no world yet, so there is nothing to go back to. */
    private final boolean first;
    private final Runnable away = this::away;
    private Scanner scanner;
    /** The task that runs; what an earlier one still says is not for this screen. */
    private int number;
    private boolean running;
    /** The app is off the screen and stays alive for the task. */
    private boolean kept;
    private JSONObject status;
    private String phase = "";
    /** Where the back button leads. */
    private Runnable back;

    WorldView(GameActivity activity, Game game, boolean first) {
        super(activity);
        this.activity = activity;
        this.game = game;
        this.first = first;
        if (first) {
            menu();
        } else {
            page("Saving your world", "", null, busy());
            game.hold();
        }
    }

    private void page(String title, String text, Runnable back, List<View> views, View beside, Button... actions) {
        if (scanner != null) scanner.stop();
        scanner = null;
        this.back = back;
        keyboard(false, this);
        show(title, text, views, beside, running ? 1000 : 400, actions);
    }

    private void page(String title, String text, Runnable back, List<View> views, Button... actions) {
        page(title, text, back, views, null, actions);
    }

    private List<View> busy() {
        return List.of(new ProgressBar(getContext()));
    }

    @Override
    void back() {
        if (back != null) back.run();
        else activity.moveTaskToBack(true);
    }

    /** The world has stopped, or could not be saved. */
    void held(boolean saved) {
        if (saved) menu();
        else page("Couldn't save your world", "Go back to the game and try again. Nothing was changed.", this::leave, List.of(),
                button("Back to the game", true, this::leave));
    }

    private void menu() {
        end();
        page("One moment", "", null, busy());
        game.stand();
    }

    /** What there is to play, after {@link #menu} asked. */
    void standing(int standing, boolean broken) {
        if (running) return;
        // The world of a backup comes before a new one, and once it is here this is no first start any more.
        if (first && standing == Native.KEPT) {
            fromBackup();
            return;
        }
        boolean fresh = first && standing == Native.NOTHING;
        Button pc = button("Continue from my PC", fresh, this::scan);
        Button earlier = button("Earlier worlds", false, () -> earlier(null, false));
        List<Button> all = new ArrayList<>();
        if (fresh) {
            all.add(button("New world", true, this::newWorld));
            all.add(pc);
            if (activity.hasEarlierWorlds()) all.add(earlier);
            page("Free Realms", "Play solo in your own world. It's saved on this " + device() + " and in its backups.", null,
                    List.of(), all.toArray(new Button[0]));
            return;
        }
        if (broken) {
            all.add(button("Try again", true, this::leave));
            all.add(button("Use the backup", false, this::fromBackup));
            all.add(earlier);
            all.add(pc);
            page("Your character couldn't get in",
                    "If trying again doesn't work, you can use your backup, an earlier world or the one on your PC.", this::leave, List.of(),
                    all.toArray(new Button[0]));
            return;
        }
        all.add(button("Back to the game", false, this::leave));
        if (activity.canCheckFiles()) all.add(button("Check game files", false, activity::checkFiles));
        all.add(earlier);
        all.add(pc);
        page("Your world", "Play on your PC or this " + device() + ". Your newest progress moves to the other one. Update Free Realms on your PC first, so both have the same version.", this::leave,
                List.of(), all.toArray(new Button[0]));
    }

    private void newWorld() {
        end();
        game.newWorld();
        activity.close(this);
    }

    private void leave() {
        end();
        game.open(null);
        activity.close(this);
    }

    // The code of the PC.

    private void scan() {
        end();
        List<Button> all = new ArrayList<>();
        all.add(button("Back", false, this::menu));
        all.add(button("Enter code", false, this::enter));
        if (activity.hasCamera()) all.add(button("Use the camera", true, () -> activity.askForCamera(this::camera)));
        page("Continue from my PC", "On your PC, open the launcher and choose Continue on your phone. Then point your " + device()
                + " at the code, or enter it.", this::menu, List.of(), all.toArray(new Button[0]));
    }

    private void camera(boolean allowed) {
        Button code = button("Enter code", true, this::enter), back = button("Back", false, this::scan);
        if (!allowed) {
            page("Continue from my PC", "Free Realms can't use the camera. Allow it in Settings, or enter the code.", this::scan,
                    List.of(), back, button("Settings", false, () -> activity.startActivity(new Intent(
                            Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + activity.getPackageName())))), code);
            return;
        }
        Scanner[] own = new Scanner[1];
        Scanner eyes = own[0] = new Scanner(getContext(), new Scanner.Eyes() {
            @Override
            public void found(String code) {
                if (scanner == own[0]) join(code);
            }

            @Override
            public void other() {
                if (scanner == own[0]) words("Continue from my PC",
                        "That's not a Free Realms code. On your PC, open the launcher and choose Continue on your phone.");
            }

            @Override
            public void noCamera() {
                if (scanner != own[0]) return;
                page("Continue from my PC", "The camera isn't available. Enter the code shown on your PC.", WorldView.this::scan,
                        List.of(), button("Back", false, WorldView.this::scan), button("Enter code", true, WorldView.this::enter));
            }
        });
        eyes.setLayoutParams(new LinearLayout.LayoutParams(px(320), px(240)));
        page("Continue from my PC", "Point your " + device() + " at the code shown on your PC.", this::scan, List.of(), eyes, back, code);
        scanner = eyes;
    }

    private void enter() {
        EditText field = new EditText(getContext());
        field.setHint("FRW1/…");
        field.setHintTextColor(0xFF7F8CA0);
        field.setTextColor(0xFFFFFFFF);
        field.setBackground(Look.line(getContext()));
        field.setPadding(px(12), px(10), px(12), px(10));
        field.setSingleLine();
        // The code is a secret: no suggestions, and no keyboard that learns it.
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD);
        field.setImeOptions(EditorInfo.IME_ACTION_GO | EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        field.setImportantForAutofill(IMPORTANT_FOR_AUTOFILL_NO);
        field.setOnEditorActionListener((view, action, event) -> {
            if (action == EditorInfo.IME_ACTION_GO) join(field.getText().toString());
            return true;
        });
        page("Enter code", "Use the code shown on your PC. It works once and expires after 3 minutes. Don't share it.", this::scan, List.of(field),
                button("Back", false, this::scan), button("Continue", true, () -> join(field.getText().toString())));
        keyboard(true, field);
    }

    private void keyboard(boolean on, View view) {
        var keyboard = getContext().getSystemService(InputMethodManager.class);
        if (on && view.requestFocus()) keyboard.showSoftInput(view, 0);
        if (!on && getWindowToken() != null) keyboard.hideSoftInputFromWindow(getWindowToken(), 0);
    }

    // A task.

    private void join(String code) {
        begin();
        Web.home();
        game.join(number, Build.MODEL, code.trim());
    }

    private void fromBackup() {
        begin();
        game.fromBackup(number, Build.MODEL);
    }

    private void earlier(String name, boolean restore) {
        begin();
        game.earlier(number, Build.MODEL, name, restore);
    }

    private void begin() {
        end();
        number++;
        running = true;
        setKeepScreenOn(true);
        page("One moment", "", this::cancel, busy(), button("Cancel", false, this::cancel));
    }

    /** Ends a task that runs, cleanly. */
    void end() {
        removeCallbacks(away);
        keep(false);
        if (running) {
            game.end();
            Web.anywhere();
        }
        running = false;
        status = null;
        phase = "";
        setKeepScreenOn(false);
    }

    /** What the task says now. */
    void task(int number, String json) {
        if (!running || number != this.number) return;
        if (json == null) {
            end();
            page("That didn't work", "The game files are missing.", this::menu, List.of(), button("Back", true, this::menu));
            return;
        }
        try {
            status = new JSONObject(json);
        } catch (JSONException e) {
            throw new IllegalStateException("the client's own words", e);
        }
        String now = status.optString("phase");
        if (now.equals(phase)) return;
        phase = now;
        look();
    }

    private void look() {
        String pc = status.optString("pc");
        Button cancel = button("Cancel", false, this::cancel);
        switch (phase) {
            case "idle", "connecting" -> page("Looking for your PC", "", this::cancel, busy(), cancel);
            case "comparing" ->
                    page(!pc.isEmpty() ? "Connected to " + pc : status.optString("way").equals("kept") ? "Your world" : "Earlier worlds", "",
                            this::cancel, busy(), cancel);
            case "ask" -> ask(pc);
            // The yes is not where the button was that led here.
            case "askPeople" -> page(status.optBoolean("anew") ? "Before you continue" : "Who has access", status.optString("warning"),
                    this::cancel, lines("people").isEmpty() ? List.of() : List.of(text(lines("people"), 15, 0xFFFFFFFF)), button("Use this world", false, () -> game.answer(PEOPLE)), cancel);
            case "copying" -> page("Moving your world", "Keep the app open.", this::cancel, busy(), cancel);
            case "waiting" -> page("Check your PC", status.optString("way").equals("receive")
                    ? "Your world is on this " + device() + ". Confirm on your PC to finish."
                    : "Your PC is asking if you want to use this world.", this::cancel, busy(), button("Stop waiting", false, this::cancel));
            case "worlds" -> list();
            default -> finish(pc);
        }
    }

    private String lines(String name) {
        return lines(status.optJSONArray(name));
    }

    private static String lines(JSONArray all) {
        StringBuilder text = new StringBuilder();
        for (int i = 0; all != null && i < all.length(); i++) text.append(i == 0 ? "" : "\n").append(all.optString(i));
        return text.toString();
    }

    private void ask(String pc) {
        String mine = lines("mine"), theirs = lines("theirs"), device = device();
        String newer = status.optBoolean("update")
                ? "\nYour PC has an older version of the game. If you play here, update your PC before you switch back." : "";
        Button cancel = button("Cancel", false, this::cancel);
        String way = status.optString("way");
        if (way.equals("kept")) {
            askKept(mine, theirs);
        } else if (way.equals("send")) {
            page("Send to my PC", "This " + device + " has your newest progress.\n" + mine, this::cancel, List.of(), cancel,
                    button("Send to my PC", true, () -> game.answer(YES)));
        } else if (way.equals("choose") && mine.isEmpty()) {
            page("Can't read the world on this " + device, status.optString("why") + "\nYour PC has this one:\n" + theirs
                    + "\nIf you use it here, the other one is saved under Earlier worlds." + newer, this::cancel, List.of(), cancel,
                    button("Use the PC's", true, () -> game.answer(THEIRS)));
        } else if (way.equals("choose")) {
            // No side is recommended, and the PC's date is its own word.
            View sides = sides("On this " + device, mine + played(0, false), "On " + pc, theirs + played(1, false));
            page("You played on both devices. Which world do you want to keep playing?",
                    "They can't be combined. We'll save the other one so you can go back to it." + newer, this::cancel, List.of(sides),
                    button("Use the " + device + "'s", false, () -> game.answer(MINE)),
                    button("Use the PC's", false, () -> game.answer(THEIRS)), button("Not now", false, this::cancel));
        } else {
            String older = status.optBoolean("older")
                    ? "\nThe world on this " + device + " is older. It'll be saved under Earlier worlds." : "";
            page("Continue this world?", theirs + "\nFrom " + pc + "." + older + newer, this::cancel, List.of(), cancel,
                    button("Continue", true, () -> game.answer(YES)));
        }
    }

    /** Go on with the world of the backup; `mine` is another one that is here too. */
    private void askKept(String mine, String theirs) {
        String device = device();
        String lost = status.optBoolean("lost") ? "\nThe newest backup can't be read, so this is the one before it." : "";
        boolean older = status.optBoolean("older");
        if (!mine.isEmpty()) {
            JSONArray at = status.optJSONArray("played");
            boolean dated = status.optBoolean("dated") && at != null && !at.isNull(0) && !at.isNull(1);
            long here = dated ? at.optLong(0) : 0, there = dated ? at.optLong(1) : 0;
            page("You have two worlds. Which one do you want to play?",
                    "They can't be combined. We'll save the other one so you can go back to it." + lost, null,
                    List.of(sides("On this " + device, mine + played(0, there < here), "In the backup", theirs + played(1, here < there))),
                    button("Use the " + device + "'s", false, () -> game.answer(MINE)),
                    button("Use the backup", false, () -> game.answer(THEIRS)));
            return;
        }
        String broken = older ? "\nThe world on this " + device + " can't be read. It's saved under Earlier worlds." : "";
        List<Button> all = new ArrayList<>();
        // With another world here, that one is settled first.
        if (!first) all.add(button("Back", false, this::menu));
        else if (!older) all.add(button("Continue from my PC", false, this::scan));
        all.add(button("Continue", true, () -> game.answer(YES)));
        page("Your backed-up world", theirs + "\nBacked up " + date(status.optLong("saved"))
                + ". Anything you did after that isn't included." + lost + broken, first ? null : this::menu, List.of(), all.toArray(new Button[0]));
    }

    private View sides(String left, String below, String right, String under) {
        LinearLayout sides = new LinearLayout(getContext());
        for (String[] side : new String[][] {{left, below}, {right, under}}) {
            LinearLayout one = new LinearLayout(getContext());
            one.setOrientation(LinearLayout.VERTICAL);
            one.addView(text(side[0], 17, Look.GOLD));
            one.addView(text(side[1], 15, Look.WORDS));
            sides.addView(one, new LinearLayout.LayoutParams(0, -2, 1));
        }
        return sides;
    }

    private String played(int side, boolean newer) {
        JSONArray at = status.optJSONArray("played");
        String when = at == null || at.isNull(side) ? "unknown" : date(at.optLong(side));
        return "\nLast played: " + when + (newer ? "\nThis one is newer." : "");
    }

    /** `seconds` are Unix's. */
    private String date(long seconds) {
        return DateUtils.formatDateTime(getContext(), seconds * 1000,
                DateUtils.FORMAT_SHOW_DATE | DateUtils.FORMAT_SHOW_YEAR | DateUtils.FORMAT_SHOW_TIME | DateUtils.FORMAT_ABBREV_ALL);
    }

    private void finish(String pc) {
        String why = status.optString("why"), way = status.optString("way");
        boolean failed = phase.equals("failed"), unreached = status.optBoolean("unreached"), full = status.optBoolean("full");
        end();
        Button play = button("Play", true, this::leave), game = button("Back to the game", true, this::leave);
        Button menu = button("Back", true, this::menu);
        if (failed && full) {
            page("Not enough room for the other world", why, this::menu, List.of(), button("Back", false, this::menu),
                    button("Earlier worlds", true, () -> earlier(null, false)));
            return;
        }
        if (failed && first && way.equals("kept")) {
            page("Couldn't open your backed-up world",
                    why + " It's saved no matter what you choose. Once the app can read it, you'll find it under Earlier worlds.", null, List.of(),
                    button("New world", false, () -> confirm("Start a new world?", "Your backed-up world won't open on its own. Once the app can read it, you'll find it under Earlier worlds.",
                            "New world", this::newWorld)),
                    button("Continue from my PC", false, this::scan), button("Try again", true, this::menu));
            return;
        }
        if (failed) {
            page("That didn't work", why + (unreached ? "\nMake sure both devices are on the same Wi-Fi." : ""), this::menu, List.of(), menu);
            return;
        }
        String untold = why.isEmpty() ? "" : "\nYour PC doesn't know about this yet. Scan a new code the next time you switch devices.";
        switch (way) {
            case "send" ->
                    page("Sent to " + pc, "Your world is on your PC now. You can keep playing there.", this::leave, List.of(), game);
            case "receive" -> page("Your world is here", "Pick up where you left off on " + pc + "." + untold, this::leave, List.of(), play);
            case "kept" -> {
                if (why.isEmpty()) leave();
                else page("Keep playing your world on this " + device(), "Can't use your backed-up world right now. " + why
                        + " It's still saved. Once the app can read it, you'll find it under Earlier worlds.", this::leave, List.of(), play);
            }
            case "restored" ->
                    page("Your earlier world is back", "The world you were playing is saved under Earlier worlds.", this::leave, List.of(), play);
            case "nothing" ->
                    page("No world yet", "There's no world on your PC or this " + device() + " yet.", this::menu, List.of(), menu);
            default -> page("You're all set", "Your PC and this " + device() + " both have your newest progress.", this::leave, List.of(), game);
        }
    }

    private void cancel() {
        int task = number;
        // The PC's world was chosen and is here already.
        boolean here = phase.equals("waiting") && status.optString("way").equals("receive");
        game.cancel(stopped -> post(() -> {
            if (!running || task != number) return;
            if (!stopped) {
                words("Moving your world", "It's too late to cancel. Your world is almost ready.");
            } else if (here) {
                untold();
            } else {
                menu();
            }
        }));
    }

    private void untold() {
        end();
        page("Your world is here", "Your PC doesn't know about this yet. Scan a new code the next time you switch devices.", this::leave, List.of(),
                button("Play", true, this::leave));
    }

    // Earlier worlds.

    private void list() {
        JSONArray worlds = status.optJSONArray("worlds");
        end();
        List<View> rows = new ArrayList<>();
        for (int i = 0; worlds != null && i < worlds.length(); i++) {
            JSONObject world = worlds.optJSONObject(i);
            if (world != null) rows.add(row(world));
        }
        String text = rows.isEmpty() ? "No earlier worlds yet. When you switch worlds, the old one is saved here."
                : first ? "" : "Your current world will be saved here too.";
        if (!rows.isEmpty()) text = (text + "\nEarlier worlds are only on this " + device() + ". Its online backup only has the world you're playing.").trim();
        page("Earlier worlds", text, this::menu, rows, button("Back", true, this::menu));
    }

    private View row(JSONObject world) {
        String characters = lines(world.optJSONArray("characters")), device = world.optString("device"), name = world.optString("name");
        String date = date(world.optLong("kept"));
        TextView words = text((characters.isEmpty() ? "A world that can't be read" : characters) + "\n" + date + ", "
                + (device.isEmpty() ? Words.bytes(world.optLong("size")) : device), 15, 0xFFFFFFFF);
        LinearLayout row = new LinearLayout(getContext());
        row.setPadding(px(10), px(6), px(8), px(6));
        row.setBackground(Look.row(getContext()));
        row.addView(words, new LinearLayout.LayoutParams(0, -2, 1));
        row.addView(button("Use this world", false, () -> confirm("Switch to this world?",
                "Your current world will be saved under Earlier worlds.", "Switch", () -> earlier(name, true))));
        row.addView(button("Delete", false,
                () -> confirm("Delete this world?", "This can't be undone.", "Delete", () -> earlier(name, false))));
        return row;
    }

    private void confirm(String title, String text, String yes, Runnable act) {
        new AlertDialog.Builder(getContext(), android.R.style.Theme_DeviceDefault_Dialog_Alert).setTitle(title).setMessage(text)
                .setNegativeButton("Cancel", null).setPositiveButton(yes, (dialog, which) -> act.run()).show();
    }

    // Leaving the app.

    /**
     * Android stops an app some time after it left the screen, without a word. So the transfer ends before, and
     * the app stays alive until then; a world that is just being moved in is finished or undone at the next start.
     */
    @Override
    void onScreen(boolean on) {
        removeCallbacks(away);
        if (!on && scanner != null) scan();
        keep(!on && running);
        if (kept) postDelayed(away, AWAY);
    }

    private void keep(boolean on) {
        if (on == kept) return;
        kept = on;
        if (on) SaveService.keep(activity.getApplicationContext());
        else SaveService.release(activity.getApplicationContext());
    }

    private void away() {
        int task = number;
        boolean here = phase.equals("waiting") && status.optString("way").equals("receive");
        game.cancel(stopped -> post(() -> {
            if (!running || task != number || !stopped) return;
            if (here) {
                untold();
                return;
            }
            end();
            page("The transfer stopped", "The app was closed for too long. Nothing was changed on this " + device()
                    + ". Show a new code on your PC and try again.", this::menu, List.of(), button("Back", true, this::menu));
        }));
    }
}
