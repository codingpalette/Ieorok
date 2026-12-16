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
