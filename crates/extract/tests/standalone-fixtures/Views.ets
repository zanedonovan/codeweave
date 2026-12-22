import { Repo } from './repo';
@CustomDialog
export struct DialogBox {
  @StorageLink('theme') theme: string = '';
  @Builder
  footer() { Text(this.theme) }
  build() { Column() { this.footer() } }
}
export class Views {
  build(repo: Repo): Repo { return repo.open(); }
}
