import {NativeModules} from 'react-native';
const device = NativeModules.BluetoothManager;
export function scan(cb: (result: string) => void) { device.startScan(cb); }
export function stop() { device.stopScan(); }
