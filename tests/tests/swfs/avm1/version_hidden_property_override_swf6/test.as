// Overriding built-in properties that only exist in later SWF versions.
// In SWFv7 and lower, the SWFv8 properties below are hidden, and setting one
// replaces it with a plain value. In SWFv8, setting one calls the built-in setter.

function check(protoName, proto, name) {
    proto[name] = "mine";
    var o = new Object();
    o.__proto__ = proto;
    var listed = false;
    for (var k in proto) {
        if (k == name) {
            listed = true;
        }
    }
    trace(protoName + "." + name + " set to \"mine\": an inheriting object reads " + o[name]
        + (listed ? ", listed by for..in" : ", not listed by for..in"));
}

check("MovieClip.prototype", MovieClip.prototype, "transform");
check("MovieClip.prototype", MovieClip.prototype, "scrollRect");
check("MovieClip.prototype", MovieClip.prototype, "filters");
check("MovieClip.prototype", MovieClip.prototype, "blendMode");
check("MovieClip.prototype", MovieClip.prototype, "cacheAsBitmap");
check("MovieClip.prototype", MovieClip.prototype, "opaqueBackground");
check("MovieClip.prototype", MovieClip.prototype, "scale9Grid");
check("Button.prototype", Button.prototype, "filters");
check("Button.prototype", Button.prototype, "blendMode");
check("Button.prototype", Button.prototype, "cacheAsBitmap");
check("Button.prototype", Button.prototype, "scale9Grid");
check("TextField.prototype", TextField.prototype, "filters");
check("TextField.prototype", TextField.prototype, "antiAliasType");
check("TextField.prototype", TextField.prototype, "gridFitType");
check("TextField.prototype", TextField.prototype, "sharpness");
check("TextField.prototype", TextField.prototype, "thickness");

// The overriding value is not read-only.
Button.prototype.filters = "second";
trace("Button.prototype.filters set again to \"second\": it reads " + Button.prototype.filters);

// A game overriding MovieClip.prototype.transform with its own method (issue #2446).
MovieClip.prototype.transform = function (property, value) {
    return "the game's transform method ran with " + property + " " + value;
};
_root.createEmptyMovieClip("clip", 1);
trace("clip.transform(\"_y\", 130) returns " + clip.transform("_y", 130));
trace("clip.scrollRect reads " + clip.scrollRect);

var deleted = delete MovieClip.prototype.scrollRect;
trace("delete MovieClip.prototype.scrollRect returns " + deleted + ", then it reads " + MovieClip.prototype.scrollRect);
