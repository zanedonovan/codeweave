#import <React/RCTBridgeModule.h>
#import <React/RCTEventEmitter.h>
@interface Place : RCTEventEmitter
@end
@implementation Place
RCT_EXPORT_MODULE(Place)
- (NSArray *)supportedEvents { return @[@"placeUpdate"]; }
- (void)reportLocation { [self sendEventWithName:@"placeUpdate" body:nil]; }
@end
