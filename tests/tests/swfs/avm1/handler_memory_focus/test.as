// Which clips can take the focus? Selection.setFocus is tried on clips whose onPress was added and taken away.
var MC = MovieClip.prototype; var tick = 0; var loose = {};
var shared = {}; shared.onPress = 1; shared.__proto__ = MC;
function make(name, depth) { var c = _root.createEmptyMovieClip(name, depth); c.beginFill(0x3366CC, 100); c.moveTo(0,0); c.lineTo(50,0); c.lineTo(50,50); c.lineTo(0,50); c.lineTo(0,0); c.endFill(); c._x = depth * 60; return c; }
make("never", 1);
make("own", 2); own.onPress = 1;
make("gone", 3); gone.onPress = 1;
make("relinked", 4); relinked.__proto__ = shared;
make("ownGone", 5); ownGone.__proto__ = shared; ownGone.onPress = 1;
function focus(when, text, name) {
    Selection.setFocus(null);
    var ok = Selection.setFocus(_root[name]);
    trace(when + ", " + text + ": " + (Selection.getFocus() == "_level0." + name ? "takes the focus" : "doesn't take the focus"));
}
function all(when) {
    focus(when, "clip that never had onPress", "never");
    focus(when, "clip with its own onPress", "own");
    focus(when, "clip whose own onPress was deleted", "gone");
    focus(when, "clip whose inherited onPress was relinked away", "relinked");
    focus(when, "clip whose own onPress was deleted and that inherits one", "ownGone");
}
_root.onEnterFrame = function() {
    _root.tick = _root.tick + 1;
    if (_root.tick == 5) { var d = delete _root.gone.onPress; d = delete _root.ownGone.onPress; _root.relinked.__proto__ = _root.MC; _root.all("Straight after"); }
    if (_root.tick == 8) { _root.all("Later"); }
    if (_root.tick == 10) { _root.loose.onPress = 1; _root.all("After onPress is set on an unrelated object"); }
    if (_root.tick == 12) { trace("Done"); }
};
stop();
