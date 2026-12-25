var loose = {}; var tick = 0;
function listNames(c) { var s = ""; for (var k in c) { s = s + k + " "; } return s == "" ? "nothing " : s; }
function focusable(c) { Selection.setFocus(null); Selection.setFocus(c); var ok = Selection.getFocus() == "_level0." + c._name; Selection.setFocus(null); return ok ? "yes" : "no"; }
function show(when, c) { trace(when + ", " + c._name + ": lists " + listNames(c) + "| can take the focus: " + focusable(c)); }
var a = _root.createEmptyMovieClip("upper_then_exact", 1);
var b = _root.createEmptyMovieClip("exact_then_upper", 2);
var d = _root.createEmptyMovieClip("deleted_in_upper", 3);
a.ONPRESS = 1; b.onPress = 1; d.onPress = 1;
show("First spelling", a); show("First spelling", b);
a.onPress = 2; b.ONPRESS = 2;
show("Second spelling", a); show("Second spelling", b);
_root.onEnterFrame = function() {
    _root.tick = _root.tick + 1;
    if (_root.tick == 4) { _root.show("Later", _root.upper_then_exact); _root.show("Later", _root.exact_then_upper); _root.show("Later", _root.deleted_in_upper);
        var p = {}; p.onPress = 1; p.__proto__ = MovieClip.prototype; _root.deleted_in_upper.__proto__ = p; }
    if (_root.tick == 7) { var x = delete _root.deleted_in_upper.ONPRESS; _root.show("Own ONPRESS deleted, onPress inherited", _root.deleted_in_upper); trace("Done"); }
};
stop();
