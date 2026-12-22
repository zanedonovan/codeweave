import { NativeEventEmitter as Emitter, NativeModules } from 'react-native';
const battery = new Emitter(NativeModules.Battery);
const place = new Emitter(NativeModules.Place);
function onBattery() {}
battery.addListener('batteryTick', onBattery);
export function subscribePlace(observer: (p: unknown) => void) {
  return place.addListener('placeUpdate', observer);
}
