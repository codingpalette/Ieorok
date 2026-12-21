#import <AppKit/AppKit.h>
#ifdef IEOROK_SPARKLE
#import <Sparkle/Sparkle.h>

// Only the GUI main thread touches these. The CLI and MCP server never start Sparkle.
static BOOL editingBlocked;
static SPUStandardUpdaterController *controller;

@interface IeorokUpdates : NSObject <SPUUpdaterDelegate, NSMenuItemValidation>
@end

@implementation IeorokUpdates

- (void)toggleChecks:(id)sender {
    SPUUpdater *updater = controller.updater;
    if (updater.automaticallyChecksForUpdates) updater.automaticallyDownloadsUpdates = NO;
    updater.automaticallyChecksForUpdates = !updater.automaticallyChecksForUpdates;
}

- (void)toggleInstall:(id)sender {
    SPUUpdater *updater = controller.updater;
    updater.automaticallyDownloadsUpdates = !updater.automaticallyDownloadsUpdates;
}

- (BOOL)validateMenuItem:(NSMenuItem *)item {
    SPUUpdater *updater = controller.updater;
    BOOL checks = updater.automaticallyChecksForUpdates;
    if (item.action == @selector(toggleChecks:)) {
        item.state = checks ? NSControlStateValueOn : NSControlStateValueOff;
    } else if (item.action == @selector(toggleInstall:)) {
        item.state = checks && updater.automaticallyDownloadsUpdates ? NSControlStateValueOn : NSControlStateValueOff;
        return checks;
    }
    return YES;
}

- (BOOL)updaterShouldRelaunchApplication:(SPUUpdater *)updater {
    if (!editingBlocked) return YES;
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"지금은 이어록을 재시작할 수 없어요";
    alert.informativeText = @"저장하지 못한 내용이나 진행 중인 AI 작업을 확인한 뒤 다시 시도하세요.";
    [alert addButtonWithTitle:@"확인"];
    [alert runModal];
    return NO;
}

- (void)updater:(SPUUpdater *)updater willInstallUpdate:(SUAppcastItem *)item {
    // Sparkle replaces the app in place. Preserve one prior copy outside the live bundle.
    NSFileManager *fm = NSFileManager.defaultManager;
    NSURL *support = [fm URLsForDirectory:NSApplicationSupportDirectory inDomains:NSUserDomainMask].firstObject;
    NSURL *dir = [support URLByAppendingPathComponent:@"Ieorok/Previous" isDirectory:YES];
    if (![fm createDirectoryAtURL:dir withIntermediateDirectories:YES attributes:nil error:nil]) return;
    NSURL *backup = [dir URLByAppendingPathComponent:@"이어록.app"];
    NSURL *temp = [dir URLByAppendingPathComponent:NSUUID.UUID.UUIDString];
    if ([fm copyItemAtURL:NSBundle.mainBundle.bundleURL toURL:temp error:nil]) {
        if ([fm fileExistsAtPath:backup.path]) {
            [fm replaceItemAtURL:backup withItemAtURL:temp backupItemName:nil options:0 resultingItemURL:nil error:nil];
        } else {
            [fm moveItemAtURL:temp toURL:backup error:nil];
        }
    }
    [fm removeItemAtURL:temp error:nil];
}
@end
#endif

void ieorok_update_blocked(bool blocked) {
#ifdef IEOROK_SPARKLE
    editingBlocked = blocked;
#else
    (void)blocked;
#endif
}

void ieorok_start_updates(void) {
    NSMenu *menu = NSApp.mainMenu.itemArray.firstObject.submenu;
    if (!menu) return;
    NSMenuItem *about = [menu insertItemWithTitle:@"이어록 정보" action:@selector(orderFrontStandardAboutPanel:) keyEquivalent:@"" atIndex:0];
    about.target = NSApp;
#ifdef IEOROK_SPARKLE
    static IeorokUpdates *settings;
    if (controller) return;
    settings = [IeorokUpdates new];
    controller = [[SPUStandardUpdaterController alloc] initWithUpdaterDelegate:settings userDriverDelegate:nil];
    [menu insertItemWithTitle:@"업데이트 확인…" action:@selector(checkForUpdates:) keyEquivalent:@"" atIndex:1].target = controller;
    [menu insertItemWithTitle:@"매일 자동으로 업데이트 확인" action:@selector(toggleChecks:) keyEquivalent:@"" atIndex:2].target = settings;
    [menu insertItemWithTitle:@"자동 다운로드 및 종료 시 설치" action:@selector(toggleInstall:) keyEquivalent:@"" atIndex:3].target = settings;
#endif
    [menu insertItem:NSMenuItem.separatorItem atIndex:menu.numberOfItems - 1];
    [menu insertItemWithTitle:@"이어록 가리기" action:@selector(hide:) keyEquivalent:@"h" atIndex:menu.numberOfItems - 1].target = NSApp;
}

// Reuse the app menu's Sparkle controller from the preferences dialog.
int ieorok_update_settings(int action) {
#ifdef IEOROK_SPARKLE
    if (!controller) return -1;
    SPUUpdater *u = controller.updater;
    if (action == 1) [controller checkForUpdates:nil];
    if (action == 2) {
        if (u.automaticallyChecksForUpdates) u.automaticallyDownloadsUpdates = NO;
        u.automaticallyChecksForUpdates = !u.automaticallyChecksForUpdates;
    }
    if (action == 3 && u.automaticallyChecksForUpdates)
        u.automaticallyDownloadsUpdates = !u.automaticallyDownloadsUpdates;
    return (u.automaticallyChecksForUpdates ? 1 : 0) | (u.automaticallyDownloadsUpdates ? 2 : 0);
#else
    (void)action;
    return -1;
#endif
}
