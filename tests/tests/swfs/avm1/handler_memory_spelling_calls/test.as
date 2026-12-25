// The same handlers under two spellings, on _root and on clips.
var tick = 0;
_root.OnLoad = function() { trace("_root.OnLoad called"); };
_root.OnEnterFrame = function() { if (_root.once != true) { _root.once = true; trace("_root.OnEnterFrame called"); } };
function unload(when, c) { c.OnUnload = function() { trace(when + ": OnUnload called"); }; c.removeMovieClip(); }
function unload2(when, c) { c.onUNLOAD = function() { trace(when + ": onUNLOAD called"); }; c.removeMovieClip(); }
var late = _root.createEmptyMovieClip("late", 3); late.OnUnload = function() { trace("Set on frame 1, removed later: OnUnload called"); };
var driver = _root.createEmptyMovieClip("driver", 9);
driver.onEnterFrame = function() {
    _root.tick = _root.tick + 1;
    if (_root.tick == 5) { _root.late.removeMovieClip(); }
    if (_root.tick == 8) { _root.unload("Later", _root.createEmptyMovieClip("c", 4)); _root.unload2("Later", _root.createEmptyMovieClip("d", 5)); }
    if (_root.tick == 15) { trace("Done"); }
};
stop();
