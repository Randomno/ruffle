// Clips with a handler under different spellings: does an unrelated set turn the flag on, does the clip take the focus, is it called?
var base = {}; base.__proto__ = MovieClip.prototype; base.onPress = function() {};
var pressNames = ["onPress", "onPRESS", "onpress", "oNPress", "OnPress", "ONPRESS", "foo"];
var enterNames = ["onEnterFrame", "onENTERFRAME", "onenterframe", "oNEnterFrame", "OnEnterFrame", "ONENTERFRAME", "foo"];
var tick = 0; var called = {}; var i;
for (i = 0; i < 7; i++) {
    var p = _root.createEmptyMovieClip("probe" + i, i); p.__proto__ = base; p.onPress = function() {};
    var o = _root.createEmptyMovieClip("own" + i, 20 + i); o[pressNames[i]] = function() {};
    var e = _root.createEmptyMovieClip("ent" + i, 40 + i); e.n = i; e[enterNames[i]] = function() { _root.called["x" + this.n] = true; };
}
function focus(c) { Selection.setFocus(null); Selection.setFocus(c); return Selection.getFocus() != null; }
_root.onEnterFrame = function() {
    _root.tick = _root.tick + 1; var t = _root.tick - 5;
    if (t >= 0 && t < 21 && t % 3 == 0) {
        var i = t / 3; var c = _root["probe" + i]; var d = delete c.onPress; var loose = {}; var nm = _root.pressNames[i];
        var before = _root.focus(c); loose[nm] = 1; var after = _root.focus(c);
        trace(nm + ": flag before " + before + ", after setting it " + after + "; clip with it takes the focus " + _root.focus(_root["own" + i]) + "; " + _root.enterNames[i] + " called " + (_root.called["x" + i] == true));
    }
};
stop();
