import { Controller as Api, Get as Read } from '@nestjs/common';
@Api('v1')
export class Health {
  @Read('ready')
  ready() { return 'ok' }
}
const chosenAtRuntime = 'actual-value';
@Api('v2')
export class Ambiguous {
  @Read(chosenAtRuntime)
  @Read('wrong-static-guess')
  ambiguous() {}
}
