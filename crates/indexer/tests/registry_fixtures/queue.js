class Queue {
  constructor() { this.tasks = []; }
  register(fn) { this.tasks.push(fn); }
  drain() { this.tasks.forEach(function (t) { t(); }); }
  weird() { const s = "tasks.forEach { $0( } tasks.push("; return s; }
}
module.exports = Queue;
