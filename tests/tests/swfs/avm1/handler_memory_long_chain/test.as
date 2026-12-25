// A clip given a chain of 300 objects in tick 3, then an unrelated onPress set in tick 6
var tick = 0; var loose = {};
var clip = _root.createEmptyMovieClip("clip", 1);
function chain(n) { var c = MovieClip.prototype; var i = 0; while (i < n) { var o = {}; o.__proto__ = c; c = o; i = i + 1; } return c; }
var c300 = chain(300);
_root.onEnterFrame = function() {
    _root.tick = _root.tick + 1;
    if (_root.tick == 3) { trace("Tick 3 runs"); _root.clip.__proto__ = _root.c300; trace("Linked"); }
    if (_root.tick == 6) { trace("Tick 6 runs"); _root.loose.onPress = 1; trace("Set an unrelated onPress"); }
    if (_root.tick == 9) { trace("Tick 9 runs"); }
};
stop();
