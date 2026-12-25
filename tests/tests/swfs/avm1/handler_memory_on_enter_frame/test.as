// Clips' enterFrame handlers run newest clip first. In each case the newer clip changes the older clip's
// onEnterFrame from its own, before the older clip's turn. What is called on the older clip in that tick and the next?
var tick = 0; var loose = {}; var rec = [];
function note(c, s) { if (_root.tick == c.at) { c.now = c.now + s + " "; } else { if (_root.tick == c.at + 1) { c.next = c.next + s + " "; } } }
function first() { _root.note(this, "first"); }
function second() { _root.note(this, "second"); }
function inherited() { _root.note(this, "inherited"); }
function resolver(name) { _root.note(this, name); return undefined; }
function none(c) {}
function base(f) { var p = {}; p.onEnterFrame = f; p.__proto__ = MovieClip.prototype; return p; }
function setSecond(c) { c.onEnterFrame = _root.second; }
function del(c) { var d = delete c.onEnterFrame; }
function unlink(c) { c.__proto__ = MovieClip.prototype; }
// name, on frame 1, two ticks before, from the newer clip
var S = [
 ["no handler; one is set", none, none, setSecond],
 ["no handler; an unrelated onPress is set two ticks before; one is set", none, function(c) { _root.loose.onPress = 1; }, setSecond],
 ["has a handler; it is replaced", function(c) { c.onEnterFrame = _root.first; }, none, setSecond],
 ["has a handler; it is deleted", function(c) { c.onEnterFrame = _root.first; }, none, del],
 ["has a handler; it is deleted and another set", function(c) { c.onEnterFrame = _root.first; }, none, function(c) { _root.del(c); _root.setSecond(c); }],
 ["had a handler, deleted two ticks before; one is set", function(c) { c.onEnterFrame = _root.first; }, del, setSecond],
 ["handler was set to null two ticks before; one is set", function(c) { c.onEnterFrame = _root.first; }, function(c) { c.onEnterFrame = null; }, setSecond],
 ["no handler; linked to an object with one", none, none, function(c) { c.__proto__ = _root.base(_root.inherited); }],
 ["inherited a handler, unlinked two ticks before; one is set", function(c) { c.__proto__ = _root.base(_root.inherited); }, unlink, setSecond],
 ["own and inherited handler; own deleted", function(c) { c.__proto__ = _root.base(_root.inherited); c.onEnterFrame = _root.first; }, none, del],
 ["own and inherited handler; own deleted and an unrelated onPress set", function(c) { c.__proto__ = _root.base(_root.inherited); c.onEnterFrame = _root.first; }, none, function(c) { _root.del(c); _root.loose.onPress = 1; }],
 ["own and inherited handler, own deleted two ticks before; one is set", function(c) { c.__proto__ = _root.base(_root.inherited); c.onEnterFrame = _root.first; }, del, setSecond],
 ["no handler, has __resolve; nothing is changed", function(c) { c.__resolve = _root.resolver; }, none, none],
 ["inherited a handler, unlinked two ticks before, has __resolve; nothing is changed", function(c) { c.__proto__ = _root.base(_root.inherited); c.__resolve = _root.resolver; }, unlink, none]
];
function driver() {
    if (_root.tick == this.at - 2) { this.before(this.older); }
    if (_root.tick == this.at) { this.act(this.older); }
}
for (var i = 0; i < S.length; i++) {
    var o = _root.createEmptyMovieClip("older" + i, 10 + 2 * i);
    var n = _root.createEmptyMovieClip("newer" + i, 11 + 2 * i);
    o.at = 6 + 5 * i; n.at = o.at; o.now = ""; o.next = ""; n.older = o;
    S[i][1](o);
    n.before = S[i][2]; n.act = S[i][3];
    n.onEnterFrame = driver;
}
function w(s) { return s == "" ? "nothing " : s; }
_root.onEnterFrame = function() {
    for (var i = 0; i < _root.S.length; i++) {
        var o = _root["older" + i];
        if (_root.tick == o.at + 2) { trace(_root.S[i][0] + ": this tick: " + _root.w(o.now) + "| next tick: " + _root.w(o.next)); }
    }
    _root.tick = _root.tick + 1;
    if (_root.tick == 90) { trace("Done"); }
};
stop();
