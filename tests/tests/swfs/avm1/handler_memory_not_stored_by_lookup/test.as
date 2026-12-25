var base = {}; base.__proto__ = MovieClip.prototype; base.onPress = function() {}; var loose = {};
var clip = _root.createEmptyMovieClip("clip", 1); var tick = 0;
function tryFocus(what) { Selection.setFocus(null); Selection.setFocus(_root.clip); trace(what + ": " + (Selection.getFocus() == null ? "refused" : "focused")); }
_root.onEnterFrame = function() {
    _root.tick = _root.tick + 1;
    if (_root.tick == 5) { _root.clip.__proto__ = _root.base; _root.tryFocus("Linked to onPress"); _root.clip.__proto__ = MovieClip.prototype; _root.tryFocus("Unlinked in the same script"); }
    if (_root.tick == 8) { _root.tryFocus("Later"); }
};
stop();
