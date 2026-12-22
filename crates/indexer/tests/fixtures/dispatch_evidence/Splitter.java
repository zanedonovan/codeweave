package com.example;

abstract class BaseIter {
  abstract int separatorStart(int start);
}

public class Splitter {
  public BaseIter make() {
    return new BaseIter() {
      @Override
      int separatorStart(int start) { return start + 1; }
    };
  }
}
