@Extend(Text) function titleStyle(size: number) {
  .fontSize(size)
}
@Entry
@Component
struct Home {
  @State count: number = 0;
  clicked() { console.log('tap') }
  build() {
    Column() {
      Text("hello").titleStyle(this.count).onClick(this.clicked)
    }
    .height(50)
  }
}
