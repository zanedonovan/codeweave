#import <X/X.h>
@interface Factory
+ (nonnull Product *)make;
- (void)step:(id)arg;
@end
@implementation Factory
+ (nonnull Product *)make { return [Product new]; }
- (void)step:(id)arg {
    [[arg get] chain];
    [[Factory make] doStuff:arg];
    [[Factory make:arg] finish];
    [_cmd unary];
    [super unary];
    arg->execute();
}
@end
