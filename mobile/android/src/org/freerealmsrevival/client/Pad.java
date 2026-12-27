package org.freerealmsrevival.client;

import android.os.VibrationEffect;
import android.os.Vibrator;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;

/** A game controller: remembers how it stands. What its buttons do is the game's matter, `app/src/pad.rs`. */
final class Pad {
    /** `kind`: 0 there is none, 1 Xbox names, 2 PlayStation signs, 3 Nintendo names. Up and right are positive. */
    record State(int device, int kind, int buttons, float leftX, float leftY, float rightX, float rightY, float leftTrigger,
            float rightTrigger) {}

    private static final int SONY = 0x054c, NINTENDO = 0x057e;
    private static final int LEFT_TRIGGER = 1 << 6, RIGHT_TRIGGER = 1 << 7;
    private static final int UP = 1 << 8, DOWN = 1 << 9, LEFT = 1 << 10, RIGHT = 1 << 11;
    private static final int CROSS = UP | DOWN | LEFT | RIGHT;

    private int buttons, device = -1;
    /** The cross, from controllers that tell it as an axis. */
    private int hat;
    private float leftX, leftY, rightX, rightY, leftTrigger, rightTrigger;

    /** The bit of a button in the order of `Button` in `pad.rs`; 0 for a key that is none. */
    private static int bit(int code) {
        return switch (code) {
            case KeyEvent.KEYCODE_BUTTON_A -> 1;
            case KeyEvent.KEYCODE_BUTTON_B -> 1 << 1;
            case KeyEvent.KEYCODE_BUTTON_X -> 1 << 2;
            case KeyEvent.KEYCODE_BUTTON_Y -> 1 << 3;
            case KeyEvent.KEYCODE_BUTTON_L1 -> 1 << 4;
            case KeyEvent.KEYCODE_BUTTON_R1 -> 1 << 5;
            case KeyEvent.KEYCODE_BUTTON_L2 -> LEFT_TRIGGER;
            case KeyEvent.KEYCODE_BUTTON_R2 -> RIGHT_TRIGGER;
            case KeyEvent.KEYCODE_DPAD_UP -> UP;
            case KeyEvent.KEYCODE_DPAD_DOWN -> DOWN;
            case KeyEvent.KEYCODE_DPAD_LEFT -> LEFT;
            case KeyEvent.KEYCODE_DPAD_RIGHT -> RIGHT;
            case KeyEvent.KEYCODE_BUTTON_START -> 1 << 12;
            case KeyEvent.KEYCODE_BUTTON_SELECT -> 1 << 13;
            case KeyEvent.KEYCODE_BUTTON_THUMBL -> 1 << 14;
            case KeyEvent.KEYCODE_BUTTON_THUMBR -> 1 << 15;
            default -> 0;
        };
    }

    /** Null when the event is not a controller's. */
    State key(KeyEvent event) {
        int bit = bit(event.getKeyCode());
        // A keyboard has arrows too.
        if (bit == 0 || (event.getSource() & InputDevice.SOURCE_GAMEPAD) != InputDevice.SOURCE_GAMEPAD
                && !of(event.getDevice())) return null;
        if (event.getAction() == KeyEvent.ACTION_DOWN) buttons |= bit;
        else buttons &= ~bit;
        return state(event.getDeviceId());
    }

    /** Null when the event is not a controller's. */
    State move(MotionEvent event) {
        if (!event.isFromSource(InputDevice.SOURCE_JOYSTICK) || event.getAction() != MotionEvent.ACTION_MOVE) return null;
        leftX = event.getAxisValue(MotionEvent.AXIS_X);
        leftY = -event.getAxisValue(MotionEvent.AXIS_Y);
        rightX = event.getAxisValue(MotionEvent.AXIS_Z);
        rightY = -event.getAxisValue(MotionEvent.AXIS_RZ);
        leftTrigger = Math.max(event.getAxisValue(MotionEvent.AXIS_LTRIGGER), event.getAxisValue(MotionEvent.AXIS_BRAKE));
        rightTrigger = Math.max(event.getAxisValue(MotionEvent.AXIS_RTRIGGER), event.getAxisValue(MotionEvent.AXIS_GAS));
        float x = event.getAxisValue(MotionEvent.AXIS_HAT_X), y = event.getAxisValue(MotionEvent.AXIS_HAT_Y);
        hat = (x < -0.5f ? LEFT : x > 0.5f ? RIGHT : 0) | (y < -0.5f ? UP : y > 0.5f ? DOWN : 0);
        return state(event.getDeviceId());
    }

    /** It went away, or the app did. Null when there was none. */
    State gone() {
        if (device == -1) return null;
        buttons = hat = 0;
        leftX = leftY = rightX = rightY = leftTrigger = rightTrigger = 0;
        device = -1;
        return new State(-1, 0, 0, 0, 0, 0, 0, 0, 0);
    }

    int device() {
        return device;
    }

    private static boolean of(InputDevice device) {
        return device != null && device.supportsSource(InputDevice.SOURCE_GAMEPAD);
    }

    private State state(int from) {
        device = from;
        InputDevice now = InputDevice.getDevice(from);
        int maker = now == null ? 0 : now.getVendorId();
        int kind = maker == SONY ? 2 : maker == NINTENDO ? 3 : 1;
        return new State(from, kind, buttons | hat, leftX, leftY, rightX, rightY, leftTrigger, rightTrigger);
    }

    /** For a moment, with a strength of 1 to 255. */
    @SuppressWarnings("deprecation") // The newer way is there from Android 12 on.
    static void shake(int id, int strength) {
        InputDevice device = InputDevice.getDevice(id);
        Vibrator vibrator = device == null ? null : device.getVibrator();
        if (vibrator != null && vibrator.hasVibrator()) vibrator.vibrate(VibrationEffect.createOneShot(150, strength));
    }
}
