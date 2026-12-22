#import "Bridge.h"
typedef struct { int age; } Payload;
typedef enum { Pending, Ready } State;
typedef unsigned long ObjectCount;
struct Entry { int tag; };
enum Kind { First, Last };
static int counter = 0;
@protocol P
- (void)run;
@end
@interface Maker : NSObject <P>
@property (readonly) int value;
+ (nullable Product *)create;
@end
@implementation Maker (Extra)
+ (nullable Product *)create { return [Product new]; }
- (void)use:(id)x { [[Maker create] run]; [super use:x]; }
@end
int Next(int n) { return combine(n); }
