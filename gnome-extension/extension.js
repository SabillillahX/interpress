// FluentRead GNOME Shell Extension - Minimal Prototype for M0.5 Window Pinning Spike
// Purpose: Test if extension approach works for Wayland overlay pinning on GNOME
// Registers D-Bus service org.fluentread.Shell at /org/fluentread/Shell
// Implements: pin_window, unpin_window, set_input_region, get_pointer_position, get_active_window_geometry

'use strict';

const { Gio, GLib, Meta, Shell, St, Clutter, cairo } = imports.gi;
const Main = imports.ui.main;
const ExtensionUtils = imports.misc.extensionUtils;
const Me = ExtensionUtils.getCurrentExtension();

const DBUS_NAME = 'org.fluentread.Shell';
const DBUS_PATH = '/org/fluentread/Shell';
const DBUS_INTERFACE = 'org.fluentread.Shell1';

let dbusService = null;
let signalSubscribers = new Set();
let pinnedWindows = new Map(); // window_id -> { actor, geometry, inputRegion }
let windowTracker = null;
let overlayGroup = null;

function log(msg) {
    log(`[FluentRead Overlay] ${msg}`);
}

function logError(msg) {
    log(`[FluentRead Overlay ERROR] ${msg}`);
}

function init() {
    log('FluentRead Overlay Helper: init()');
}

function enable() {
    log('FluentRead Overlay Helper: enable()');

    // Create overlay group for pinned windows (above normal windows, below top bar)
    overlayGroup = new St.Widget({
        name: 'FluentReadOverlayGroup',
        x: 0,
        y: 0,
        width: 0,
        height: 0,
        reactive: false,
        track_hover: false,
    });
    Main.uiGroup.add_child(overlayGroup);
    overlayGroup.raise_top();

    // Register D-Bus service
    registerDBusService();

    // Track window focus and geometry changes
    startWindowTracking();

    log('FluentRead Overlay Helper: enabled');
}

function disable() {
    log('FluentRead Overlay Helper: disable()');

    stopWindowTracking();
    unregisterDBusService();

    // Unpin all windows
    for (let [windowId, data] of pinnedWindows) {
        unpinWindow(windowId);
    }
    pinnedWindows.clear();

    // Remove overlay group
    if (overlayGroup) {
        overlayGroup.destroy();
        overlayGroup = null;
    }

    log('FluentRead Overlay Helper: disabled');
}

function registerDBusService() {
    const interfaceXML = `
    <node>
        <interface name="${DBUS_INTERFACE}">
            <method name="Ping">
                <arg type="s" name="response" direction="out"/>
            </method>
            <method name="GetPointerPosition">
                <arg type="i" name="x" direction="out"/>
                <arg type="i" name="y" direction="out"/>
            </method>
            <method name="GetActiveWindowGeometry">
                <arg type="(iiissi)" name="geometry" direction="out"/>
            </method>
            <method name="PinWindow">
                <arg type="s" name="window_id" direction="in"/>
                <arg type="i" name="x" direction="in"/>
                <arg type="i" name="y" direction="in"/>
                <arg type="i" name="width" direction="in"/>
                <arg type="i" name="height" direction="in"/>
            </method>
            <method name="UnpinWindow">
                <arg type="s" name="window_id" direction="in"/>
            </method>
            <method name="SetInputRegion">
                <arg type="s" name="window_id" direction="in"/>
                <arg type="a(iiii)" name="rectangles" direction="in"/>
            </method>
            <method name="SubscribeSignals"/>
            <method name="UnsubscribeSignals"/>
            <signal name="WindowSignal">
                <arg type="a{sv}" name="signal_data"/>
            </signal>
        </interface>
    </node>`;

    const dbusInfo = Gio.DBusNodeInfo.new_for_xml(interfaceXML);
    const interfaceInfo = dbusInfo.interfaces[0];

    dbusService = Gio.DBusExportedObject.wrapJSObject(interfaceInfo, {
        Ping: () => {
            return new GLib.Variant('(s)', ['pong']);
        },
        GetPointerPosition: () => {
            const [x, y] = getPointerPosition();
            return new GLib.Variant('(ii)', [x, y]);
        },
        GetActiveWindowGeometry: () => {
            const geom = getActiveWindowGeometry();
            return new GLib.Variant('((iiissi))', [[geom.x, geom.y, geom.width, geom.height, geom.title, geom.app_id, geom.monitor]]);
        },
        PinWindow: (invocation, windowId, x, y, width, height) => {
            try {
                pinWindow(windowId, x, y, width, height);
                invocation.return_value(null);
            } catch (e) {
                invocation.return_dbus_error('org.freedesktop.DBus.Error.Failed', e.message);
            }
        },
        UnpinWindow: (invocation, windowId) => {
            try {
                unpinWindow(windowId);
                invocation.return_value(null);
            } catch (e) {
                invocation.return_dbus_error('org.freedesktop.DBus.Error.Failed', e.message);
            }
        },
        SetInputRegion: (invocation, windowId, rectangles) => {
            try {
                setInputRegion(windowId, rectangles);
                invocation.return_value(null);
            } catch (e) {
                invocation.return_dbus_error('org.freedesktop.DBus.Error.Failed', e.message);
            }
        },
        SubscribeSignals: (invocation) => {
            signalSubscribers.add(invocation.get_sender());
            invocation.return_value(null);
        },
        UnsubscribeSignals: (invocation) => {
            signalSubscribers.delete(invocation.get_sender());
            invocation.return_value(null);
        },
    });

    try {
        dbusService.export(Gio.DBus.session, DBUS_PATH);
        Gio.DBus.session.own_name(DBUS_NAME, Gio.BusNameOwnerFlags.NONE,
            () => log(`D-Bus name ${DBUS_NAME} acquired`),
            () => log(`Failed to acquire D-Bus name ${DBUS_NAME}`)
        );
    } catch (e) {
        logError(`Failed to register D-Bus service: ${e.message}`);
    }
}

function unregisterDBusService() {
    if (dbusService) {
        dbusService.unexport();
        dbusService = null;
    }
    Gio.DBus.session.unown_name(DBUS_NAME);
}

function getPointerPosition() {
    const display = Clutter.get_default_backend().get_default_display();
    const [, x, y] = display.get_default_seat().get_pointer().get_position();
    return [x, y];
}

function getActiveWindowGeometry() {
    const window = global.display.focus_window;
    if (!window) {
        return { x: 0, y: 0, width: 0, height: 0, title: '', app_id: '', monitor: -1 };
    }

    const frame = window.get_frame();
    const [x, y] = frame ? frame.get_position() : window.get_position();
    const [width, height] = frame ? frame.get_size() : window.get_size();
    const title = window.get_title() || '';
    const app_id = window.get_wm_class() || window.get_role() || '';
    const monitor = window.get_monitor();

    return { x, y, width, height, title, app_id, monitor };
}

function pinWindow(windowId, x, y, width, height) {
    log(`Pinning window ${windowId} at (${x}, ${y}) size ${width}x${height}`);

    // Create an overlay actor in the UI layer (above all windows)
    const overlayActor = new St.Widget({
        name: `FluentReadOverlay-${windowId}`,
        x: x,
        y: y,
        width: width,
        height: height,
        reactive: false, // Click-through by default
        track_hover: false,
    });

    // Add to overlay group (above windows, below top bar)
    if (overlayGroup) {
        overlayGroup.add_child(overlayActor);
    } else {
        Main.uiGroup.add_child(overlayActor);
    }

    // Keep above other windows
    overlayActor.raise_top();

    // Remove from Alt-Tab, dock, overview
    // This is done by not adding to window tracker and using overlay layer

    // Set empty input region for click-through
    setInputRegionInternal(overlayActor, null);

    pinnedWindows.set(windowId, {
        actor: overlayActor,
        geometry: { x, y, width, height },
        inputRegion: null
    });

    emitSignal('window_pinned', { window_id: windowId, x, y, width, height });
}

function unpinWindow(windowId) {
    log(`Unpinning window ${windowId}`);

    const data = pinnedWindows.get(windowId);
    if (data && data.actor) {
        data.actor.destroy();
    }
    pinnedWindows.delete(windowId);

    emitSignal('window_unpinned', { window_id: windowId });
}

function setInputRegion(windowId, rectangles) {
    const data = pinnedWindows.get(windowId);
    if (!data || !data.actor) {
        log(`Window ${windowId} not pinned`);
        return;
    }

    setInputRegionInternal(data.actor, rectangles);
    data.inputRegion = rectangles;
}

function setInputRegionInternal(actor, rectangles) {
    // For Wayland/GNOME Shell, we use the input region API
    if (!rectangles || rectangles.length === 0) {
        // Empty region = click-through
        actor.set_input_region(null);
    } else {
        // Create region from rectangles
        const region = new cairo.Region();
        for (const rect of rectangles) {
            region.union(new cairo.RectangleInt({ x: rect[0], y: rect[1], width: rect[2], height: rect[3] }));
        }
        actor.set_input_region(region);
    }
}

function startWindowTracking() {
    // Track global window focus changes
    global.display.connect('notify::focus-window', () => {
        const geom = getActiveWindowGeometry();
        emitSignal('active_window_changed', geom);
    });
}

function stopWindowTracking() {
    if (windowTracker) {
        for (const [windowId, handlers] of windowTracker) {
            const window = global.display.focus_window; // Simplified
            for (const handlerId of handlers) {
                if (window) window.disconnect(handlerId);
            }
        }
        windowTracker.clear();
    }
}

function emitSignal(signalType, data) {
    const signalData = {
        signal_type: signalType,
        ...data,
        timestamp: Date.now()
    };

    const variant = new GLib.Variant('a{sv}', signalData);

    // Emit to all subscribers
    for (const sender of signalSubscribers) {
        try {
            Gio.DBus.session.emit_signal(
                null, // destination (null = broadcast)
                DBUS_PATH,
                DBUS_INTERFACE,
                'WindowSignal',
                new GLib.Variant('(a{sv})', [signalData])
            );
        } catch (e) {
            logError(`Failed to emit signal: ${e.message}`);
        }
    }
}
