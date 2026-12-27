package org.freerealmsrevival.client;

import java.util.ArrayDeque;
import java.util.Locale;

/**
 * What the download screen says, as in `ios/FreeRealms/Download.swift`. Nothing of Android is in here, so
 * `test/WordsTest.java` runs on any computer.
 */
final class Words {
    private Words() {}

    /** Why the screen is there, besides what the download itself says. */
    enum Why {
        /** There are no files yet. */
        FIRST,
        /** The app is newer than the files. */
        UPDATE,
        /** The same, but the older files do as well. */
        PATCH,
        /** The files are all there, and yet the game does not open. */
        BROKEN,
        /** The player's own copy is not whole. */
        LACKS,
        /** The player's own copy is not whole and of another release. */
        FOREIGN
    }

    record Page(String title, String text, String main, String second) {}

    /** `lacks` says what is missing, if that is why. */
    static Page page(Fetch.Status status, Why why, String lacks, String device) {
        String button = status.done() > 0 ? "Resume" : "Download";
        String own = "I have the files";
        String other = why == Why.LACKS ? "Play without them" : why == Why.PATCH ? "Play now, update later" : own;
        String needed = why == Why.UPDATE ? " You need this update to play." : "";
        String total = bytes(status.total()), disk = bytes(status.disk()), room = bytes(status.need());
        String takes = total + " over Wi-Fi. They take up " + disk + " on this " + device + ", and you'll need " + room
                + " free to install them.";
        return switch (status.phase()) {
            case Fetch.LISTING -> new Page("Getting ready", "This won't use much data.", "Pause", other);
            case Fetch.COMPARING, Fetch.CHECKING -> new Page("Checking your files", "This won't use much data.", "Pause", other);
            case Fetch.DOWNLOADING -> new Page("Downloading",
                    "You can use other apps while you wait. If Android stops the download, it picks up where it left off when you come back.",
                    "Pause", other);
            case Fetch.WAITING -> {
                String second = other.equals(own) ? "Pause" : other;
                yield switch (status.problem()) {
                    case Fetch.OFFLINE -> new Page("You're offline", "The download will pick up when you're back online." + needed,
                            "Try again", second);
                    case Fetch.NOT_ALLOWED -> new Page("Waiting for Wi-Fi", "The download will pick up when you're back on Wi-Fi." + needed,
                            "Use cellular data", second);
                    default -> new Page("Can't reach the download server", "Retrying…" + (status.done() > 0 ? " Your progress is saved." : "") + needed,
                            "Try again", second);
                };
            }
            case Fetch.FAILED -> failed(status, device, other);
            default -> {
                if (why == Why.BROKEN) {
                    yield new Page("The game won't open", "Some game files may be damaged. The app can check them and replace any bad "
                            + "ones. Your character is safe.", "Check files", other);
                }
                if (why == Why.LACKS && status.done() == 0) {
                    yield new Page("Some files are missing", "Your copy of the game isn't complete. " + lacks + " You can download "
                            + "just what's missing: " + total + ". You'll need " + room + " free on this " + device
                            + ". Without it, parts of the game will be empty or invisible.", button, other);
                }
                if (why == Why.FOREIGN) {
                    yield new Page("Different game version", "Your copy of the game is a different version, or some of its files are "
                            + "damaged. The app won't change it. It can download its own files instead: " + takes, button, other);
                }
                if (status.done() > 0) yield new Page("Download paused", "Your progress is saved." + needed, button, other);
                if (why == Why.UPDATE || why == Why.PATCH) {
                    boolean patch = why == Why.PATCH;
                    yield new Page(patch ? "Update available" : "Time to update",
                            (patch ? "New game files are ready" : "This version of the app needs new game files before you can play")
                            + ": up to " + total + ". You'll need " + room + " free on this " + device + ". Your character is safe."
                            + (patch ? " You can also play now and update later." : ""), button, other);
                }
                yield new Page("Download the game", "Free Realms needs the original game files, which don't come with this app. You "
                        + "can download them from the community server: " + takes, button, other);
            }
        };
    }

    private static Page failed(Fetch.Status status, String device, String other) {
        return switch (status.problem()) {
            case Fetch.NO_SPACE -> new Page("Not enough storage", "Free up " + (status.need() > 0 ? bytes(status.need()) + " more"
                    : "some space") + " on this " + device + ", then try again.", "Try again", other);
            case Fetch.DAMAGED -> new Page("Couldn't finish the download",
                    "Some files kept arriving damaged, so they weren't saved. Try again in a few minutes.", "Try again", other);
            case Fetch.RELEASE -> new Page("Can't use this download", "The app couldn't verify the list of files, so nothing was "
                    + "changed. Check for an app update, or try again later.", "Try again", other);
            case Fetch.DISK -> new Page("Couldn't save the files", "This " + device + " couldn't read or save a file. Restart it, "
                    + "then try again.", "Check and try again", other);
            default -> new Page("Couldn't finish the download", (status.done() > 0 ? "Your progress is saved. " : "")
                    + "Try again in a few minutes.", "Try again", other);
        };
    }

    static String mobileData(Fetch.Status status) {
        String left = bytes(Math.max(status.total() - status.done(), 0));
        return "You're not on regular Wi-Fi. There's up to " + left + " left to download, and your carrier may charge you for it.";
    }

    static String amount(Fetch.Status status) {
        return bytes(status.done()) + " of " + bytes(status.total());
    }

    static int permille(Fetch.Status status) {
        return status.total() <= 0 ? 0 : (int) Math.min(1000, status.done() * 1000.0 / status.total());
    }

    /** As the device's own settings count, a gigabyte is a thousand megabytes. Never kilobytes, and only nothing is 0. */
    static String bytes(long count) {
        long tenths = count == 0 ? 0 : Math.max((count + 50_000) / 100_000, 1);
        if (tenths >= 10_000) return String.format(Locale.ROOT, "%.2f GB", count / 1e9);
        return tenths % 10 == 0 ? tenths / 10 + " MB" : tenths / 10 + "." + tenths % 10 + " MB";
    }

    /** How fast it was over the last seconds, and so how long it still takes. */
    static final class Speed {
        private record Seen(long at, long bytes) {}

        private final ArrayDeque<Seen> seen = new ArrayDeque<>();

        void take(long millis, long bytes) {
            seen.add(new Seen(millis, bytes));
            while (millis - seen.getFirst().at > 15_000) seen.removeFirst();
        }

        /** Null while nobody can tell. */
        String left(long bytes) {
            if (seen.isEmpty()) return null;
            Seen first = seen.getFirst(), last = seen.getLast();
            if (last.at - first.at <= 4000 || last.bytes <= first.bytes) return null;
            double minutes = bytes / ((last.bytes - first.bytes) / (double) (last.at - first.at)) / 60_000;
            return minutes < 1 ? "less than a minute left" : "about " + (long) Math.ceil(minutes) + " min left";
        }
    }
}
