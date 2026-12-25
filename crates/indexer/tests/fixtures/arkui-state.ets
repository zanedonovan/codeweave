@Entry
@Component
struct Page {
  @State todos: string[] = [];
  @State count: number = 0;

  addTodo(t: string): void {
    this.todos.push(t);
  }

  reset(): void {
    this.count = 0;
  }

  describeCount(): string {
    return `count is ${this.count}`;
  }

  build() {
    Column() {
      Text(this.describeCount())
    }
  }
}
