package com.example
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod
import com.facebook.react.bridge.Callback

class BluetoothModule(ctx: ReactApplicationContext) : ReactContextBaseJavaModule(ctx) {
  override fun getName(): String = "BluetoothManager"
  @ReactMethod fun startScan(cb: Callback) {cb.invoke("ok")}
  @ReactMethod() public fun stopScan(): Unit {}
}
