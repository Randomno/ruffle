var base = {}; base.__proto__ = MovieClip.prototype; base.onPress = function() {};
var loose = {};
function make(d) { var c = _root.createEmptyMovieClip("clip" + d, d); c.__proto__ = _root.base; return c; }
make(1); make(2); make(3);
var never = _root.createEmptyMovieClip("never", 9);
function tryFocus(c, what) { Selection.setFocus(null); Selection.setFocus(c); trace(what + ": " + (Selection.getFocus() == null ? "refused" : "focused")); }
var tick = 0;
_root.onEnterFrame = function() {
    _root.tick = _root.tick + 1;
    if (_root.tick == 5) {
        _root.clip1.__proto__ = MovieClip.prototype;
        _root.tryFocus(_root.clip1, "Flag off, inherited onPress removed");
        _root.tryFocus(_root.never, "Flag off, never had one");
        _root.clip2.__proto__ = MovieClip.prototype;
        _root.loose.onPress = 1;
        _root.tryFocus(_root.clip2, "Flag on, inherited onPress removed just before");
        _root.tryFocus(_root.clip1, "Flag on, the first clip again");
        _root.tryFocus(_root.never, "Flag on, never had one");
        _root.clip3.__proto__ = MovieClip.prototype;
        _root.tryFocus(_root.clip3, "Flag on, inherited onPress removed while on");
    }
    if (_root.tick == 8) { _root.tryFocus(_root.clip2, "Later, flag off, second clip"); _root.tryFocus(_root.clip3, "Later, flag off, third clip"); }
};
stop();
