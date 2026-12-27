import {memo as cache, forwardRef as wrap} from 'react';
import * as React from 'react';
function useThing(): string {return 'ok';}
export const Button=cache(wrap<HTMLButtonElement, {}>((_props,ref)=>{
  const value=useThing();
  return <button ref={ref}>{value}<Child/></button>;
}));
export const Other=React.memo(React.forwardRef<HTMLSpanElement, {}>((_props,ref)=><span ref={ref}><Child/></span>));
export const Single=wrap<HTMLButtonElement, {}>((_props,ref)=><button ref={ref}/>);
export const Again=cache(Single);
function Child(){return <i/>;}
