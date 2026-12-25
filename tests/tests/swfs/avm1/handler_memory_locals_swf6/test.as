// Each function runs on its own tick. Then a clip whose own onPress was deleted, and that inherits one, is focused.
var shared = {}; shared.onPress = 1; shared.__proto__ = MovieClip.prototype; var tick = 0;
function probe(what) { var c = _root.probeClip; Selection.setFocus(null); Selection.setFocus(c); trace(what + ": " + (Selection.getFocus() != null ? "takes the focus" : "doesn't take the focus")); }
var probeClip = _root.createEmptyMovieClip("probeClip", 20); probeClip.__proto__ = shared; probeClip.onPress = 1;
function plain() { eval("tick"); var foo = 1; foo = 2; }
function register() { var onPress = 1; onPress = 2; }
function declared() { eval("tick"); var onPress; }
function initialised() { eval("tick"); var onPress = 1; }
function parameter(onPress) { eval("tick"); }
_root.onEnterFrame = function() {
    _root.tick = _root.tick + 1; var t = _root.tick;
    if (t == 4) { var d = delete _root.probeClip.onPress; }
    if (t == 6) { _root.plain(); _root.probe("Local variable foo"); }
    if (t == 9) { _root.register(); _root.probe("Local variable onPress in a register"); }
    if (t == 12) { _root.declared(); _root.probe("Local variable onPress declared without a value"); }
    if (t == 15) { _root.initialised(); _root.probe("Local variable onPress set"); }
    if (t == 18) { _root.parameter(1); _root.probe("Parameter named onPress"); trace("Done"); }
};
stop();
