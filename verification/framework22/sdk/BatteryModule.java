package com.example;
import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.bridge.ReactContext;
import com.facebook.react.bridge.ReactContextBaseJavaModule;
import com.facebook.react.bridge.ReactMethod;
import com.facebook.react.modules.core.DeviceEventManagerModule;
public class BatteryModule extends ReactContextBaseJavaModule {
  public BatteryModule(ReactApplicationContext ctx) { super(ctx); }
  @Override public String getName() { return "Battery"; }
  @ReactMethod public void report() {
    sendEvent(getReactApplicationContext(), "batteryTick", null);
  }
  private void sendEvent(ReactContext ctx, java.lang.String event, java.lang.Object data) {
    ctx.getJSModule(DeviceEventManagerModule.RCTDeviceEventEmitter.class).emit(event, data);
  }
  @ReactMethod public void addListener(String name) {}
  @ReactMethod public void removeListeners(double count) {}
}
