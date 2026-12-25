// Runs on frame 1.
var a = {};
var b = {};
a.__proto__ = b;
trace("Closing the prototype loop");
b.__proto__ = a;
trace("Closed the prototype loop");
stop();
