@Styles function bright() {
  .width(20)
  .height(30)
}
@Builder
function sketch() { Text('outer') }
@Component
struct Panel {
  @State items: string[] = []
  onTap() { console.log('tap') }
  build() {
    Column() {
      ForEach(this.items, (x: string) => {
        Text(x).fontSize(12).onClick(() => this.onTap())
      })
      Row() { Text('tail') }.bright()
    }
    .onClick(this.onTap)
  }
}
