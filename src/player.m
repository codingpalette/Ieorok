#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>

// Let GPUI handle clicks and drag-and-drop over the movie.
@interface IeorokVideoView : NSView
@property(nonatomic, strong) AVPlayerLayer *movie;
@property(nonatomic) NSInteger seekGeneration;
@property(nonatomic) double seekingTo;
@end

@implementation IeorokVideoView
- (NSView *)hitTest:(NSPoint)point { return nil; }
- (void)layout {
    [super layout];
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    self.movie.frame = self.bounds;
    [CATransaction commit];
}
@end

void *movie_open(void *view, const char *path) {
    NSView *parent = (__bridge NSView *)view;
    NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
    IeorokVideoView *video = [[IeorokVideoView alloc] initWithFrame:NSZeroRect];
    video.seekingTo = -1;
    video.wantsLayer = YES;
    video.layer.backgroundColor = NSColor.blackColor.CGColor;
    video.movie = [AVPlayerLayer playerLayerWithPlayer:[AVPlayer playerWithURL:url]];
    video.movie.videoGravity = AVLayerVideoGravityResizeAspect;
    [video.layer addSublayer:video.movie];
    [parent addSubview:video];
    return (__bridge_retained void *)video;
}

void movie_bounds(void *ptr, double x, double y, double width, double height) {
    IeorokVideoView *video = (__bridge IeorokVideoView *)ptr;
    NSView *parent = video.superview;
    CGFloat top = parent.isFlipped ? y : NSHeight(parent.bounds) - y - height;
    NSRect rect = NSMakeRect(x, top, width, height);
    if (!NSEqualRects(video.frame, rect)) video.frame = rect;
}

void movie_close(void *ptr) {
    IeorokVideoView *video = (__bridge_transfer IeorokVideoView *)ptr;
    [video.movie.player pause];
    [video.movie.player replaceCurrentItemWithPlayerItem:nil];
    [video removeFromSuperview];
}

bool movie_has_video(void *ptr) {
    AVPlayerItem *item = ((__bridge IeorokVideoView *)ptr).movie.player.currentItem;
    return item.presentationSize.width > 0 && item.presentationSize.height > 0;
}
double movie_length(void *ptr) {
    AVPlayerItem *item = ((__bridge IeorokVideoView *)ptr).movie.player.currentItem;
    if (item.status == AVPlayerItemStatusFailed) return -1;
    if (item.status != AVPlayerItemStatusReadyToPlay) return 0;
    double seconds = CMTimeGetSeconds(item.duration);
    return isfinite(seconds) && seconds > 0 ? seconds : -1;
}

double movie_time(void *ptr) {
    IeorokVideoView *video = (__bridge IeorokVideoView *)ptr;
    if (video.seekingTo >= 0) return video.seekingTo;
    return CMTimeGetSeconds(video.movie.player.currentTime);
}

void movie_seek(void *ptr, double seconds) {
    IeorokVideoView *video = (__bridge IeorokVideoView *)ptr;
    NSInteger generation = ++video.seekGeneration;
    video.seekingTo = seconds;
    __weak IeorokVideoView *weakVideo = video;
    [video.movie.player seekToTime:CMTimeMakeWithSeconds(seconds, 1000)
                    toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero
                  completionHandler:^(BOOL finished) {
        (void)finished;
        dispatch_async(dispatch_get_main_queue(), ^{
            if (weakVideo.seekGeneration == generation) weakVideo.seekingTo = -1;
        });
    }];
}

float movie_rate(void *ptr) {
    return ((__bridge IeorokVideoView *)ptr).movie.player.rate;
}
void movie_set_rate(void *ptr, float speed) {
    ((__bridge IeorokVideoView *)ptr).movie.player.rate = speed;
}

// Use the worker thread to sequence the five independent decode requests.
static CGImageRef copyFrame(AVAssetImageGenerator *generator, CMTime time) {
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    __block CGImageRef frame = NULL;
    [generator generateCGImagesAsynchronouslyForTimes:@[[NSValue valueWithCMTime:time]]
        completionHandler:^(CMTime requested, CGImageRef image, CMTime actual,
                            AVAssetImageGeneratorResult result, NSError *error) {
            (void)requested; (void)actual; (void)result; (void)error;
            if (image) frame = CGImageRetain(image);
            dispatch_semaphore_signal(done);
        }];
    dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
    return frame;
}

// Independent decoder on a worker thread. No playback seek or screen permission.
void movie_storyboard(const char *path, const uint64_t *times, void *output,
                      void (*receive)(void *, const uint8_t *, size_t)) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        AVAssetImageGenerator *generator = [AVAssetImageGenerator
            assetImageGeneratorWithAsset:[AVURLAsset URLAssetWithURL:url options:nil]];
        generator.appliesPreferredTrackTransform = YES;
        generator.maximumSize = CGSizeMake(960, 540);
        generator.requestedTimeToleranceBefore = kCMTimeZero;
        generator.requestedTimeToleranceAfter = kCMTimeZero;
        NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
            pixelsWide:1920 pixelsHigh:540 bitsPerSample:8 samplesPerPixel:4
            hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace
            bytesPerRow:0 bitsPerPixel:0];
        NSGraphicsContext *context = [NSGraphicsContext graphicsContextWithBitmapImageRep:bitmap];
        if (!context) return;
        CGContextRef ctx = context.CGContext;
        CGContextSetRGBFillColor(ctx, 0.06, 0.08, 0.12, 1);
        CGContextFillRect(ctx, CGRectMake(0, 0, 1920, 540));
        // Core Graphics has a bottom-left origin. Read each side top to bottom.
        const CGRect boxes[5] = {
            {{0,270},{480,270}}, {{0,0},{480,270}}, {{480,0},{960,540}},
            {{1440,270},{480,270}}, {{1440,0},{480,270}}
        };
        for (int i=0; i<5; i++) {
            CMTime t = CMTimeMake(times[i], 1000);
            CGImageRef frame = copyFrame(generator, t);
            if (!frame) {
                generator.requestedTimeToleranceBefore = CMTimeMake(1, 2);
                generator.requestedTimeToleranceAfter = CMTimeMake(1, 2);
                frame = copyFrame(generator, t);
                generator.requestedTimeToleranceBefore = kCMTimeZero;
                generator.requestedTimeToleranceAfter = kCMTimeZero;
            }
            if (!frame) return;
            CGRect box = CGRectInset(boxes[i], 2, 2);
            CGFloat w = CGImageGetWidth(frame), h = CGImageGetHeight(frame);
            CGFloat scale = MIN(box.size.width / w, box.size.height / h);
            CGRect rect = CGRectMake(CGRectGetMidX(box) - w*scale/2,
                                     CGRectGetMidY(box) - h*scale/2, w*scale, h*scale);
            CGContextDrawImage(ctx, rect, frame);
            CGImageRelease(frame);
        }
        NSData *png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        if (png.length) receive(output, png.bytes, png.length);
    }
}

// A draft can include private dialogue. Check the registered destination first.
bool grok_bot_available(void) {
    NSURL *url = [NSURL URLWithString:@"grokbot://app/v1/prompt"];
    NSURL *app = [NSWorkspace.sharedWorkspace URLForApplicationToOpenURL:url];
    return app && [[[NSBundle bundleWithURL:app] bundleIdentifier] isEqualToString:@"com.anysphere.sand"];
}
