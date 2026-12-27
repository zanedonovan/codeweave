import {memo as cache, forwardRef as wrap} from 'react';
import * as React from 'react';
const localWrap = React.forwardRef;
const localMemo = React.memo;
function helper(ref: React.ForwardedRef<HTMLButtonElement>) {
  return <button ref={ref}><ControlChild/></button>;
}
export const UnknownForward = cache(localWrap<HTMLButtonElement, {}>((_props,ref)=><button ref={ref}><ControlChild/></button>));
export const UnknownMemo = localMemo(wrap<HTMLButtonElement, {}>((_props,ref)=><button ref={ref}><ControlChild/></button>));
export const TwoLevels = cache(cache(wrap<HTMLButtonElement, {}>((_props,ref)=><button ref={ref}><ControlChild/></button>)));
export const Comparator = cache(wrap<HTMLButtonElement, {}>((_props,ref)=><button ref={ref}><ControlChild/></button>),()=>true);
export const IndirectRender = cache(wrap<HTMLButtonElement, {}>((_props,ref)=>helper(ref)));
export const Optional = cache(wrap?.<HTMLButtonElement, {}>((_props,ref)=><button ref={ref}><ControlChild/></button>));
export const OptionalMemo = cache?.(wrap<HTMLButtonElement, {}>((_props,ref)=><button ref={ref}><ControlChild/></button>));
function ControlChild(){return <i/>;}
