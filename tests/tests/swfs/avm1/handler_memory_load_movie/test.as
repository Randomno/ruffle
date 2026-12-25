var MC = MovieClip.prototype; var tick = 0; var loose = {};
var shared = {}; shared.onPress = 1; shared.__proto__ = MC;
var texts = ["own onPress", "own onPress, movie loaded", "inherited onPress, movie loaded",
  "inherited onPress relinked away", "inherited onPress relinked away, movie loaded", "inherited onPress relinked away, unloaded"];
for (var i = 0; i < 6; i++) { var c = _root.createEmptyMovieClip("clip" + i, i); if (i < 2) { c.onPress = 1; } else { c.__proto__ = shared; } }
var probe = _root.createEmptyMovieClip("probe", 20); probe.__proto__ = shared; probe.onPress = 1;
function focusable(c) { Selection.setFocus(null); Selection.setFocus(c); var ok = Selection.getFocus() != null; Selection.setFocus(null); return ok ? "takes the focus" : "doesn't take the focus"; }
_root.onEnterFrame = function() {
    _root.tick = _root.tick + 1; var i;
    if (_root.tick == 4) { for (i = 3; i < 6; i++) { _root["clip" + i].__proto__ = _root.MC; } var d = delete _root.probe.onPress; }
    if (_root.tick == 6) {
        trace("Clip whose own onPress was deleted and that inherits one: " + _root.focusable(_root.probe));
        _root.clip1.loadMovie("child.swf"); _root.clip2.loadMovie("child.swf"); _root.clip4.loadMovie("child.swf");
        _root.clip5.unloadMovie();
    }
    if (_root.tick == 40) {
        for (i = 0; i < 6; i++) { var c = _root["clip" + i]; trace(_root.texts[i] + ": " + _root.focusable(c) + ", clip.onPress is " + c.onPress); }
        trace("Done");
    }
};
stop();
