// Source: ios/src/mindustry/ios/IOSLauncher.java
#import <Foundation/Foundation.h>

extern int mindustry_ios_main(int argc, char **argv);

int main(int argc, char **argv) {
    @autoreleasepool {
        return mindustry_ios_main(argc, argv);
    }
}
