// Frame 1. Each clip has its own onPress and inherits another.
var base = {};
base.__proto__ = MovieClip.prototype;
base.onPress = function() {};
for (var i = 1; i <= 4; i++) {
    var clip = _root.createEmptyMovieClip("clip" + i, i);
    clip.__proto__ = base;
    clip.onPress = function() {};
}

// A class with onPress in its prototype. It has nothing to do with the clips.
var Parent = function() {};
Parent.prototype.onPress = function() {};
var Child = function() {};

// Deletes a clip's own onPress, then tries to focus the clip.
function check(clip, when) {
    var deleted = delete clip.onPress;
    Selection.setFocus(null);
    Selection.setFocus(clip);
    trace(when + ", focus is: " + Selection.getFocus());
}
