// A small app that posts real iOS notifications, to test the in-game popup.
//
// Build it on the jailbroken iPhone (see build.sh), install the .ipa on the
// phone (the vphone), then tap Send and swipe up to the Home screen. iOS drops
// a notification of an app that is on screen, banner and record alike, so the
// app asks for its own banner and the test does not need the swipe.
#import <UIKit/UIKit.h>
#import <UserNotifications/UserNotifications.h>

@interface AppDelegate : UIResponder <UIApplicationDelegate, UNUserNotificationCenterDelegate>
@property (nonatomic, strong) UIWindow *window;
@end

@interface RootController : UIViewController <UITextFieldDelegate>
@property (nonatomic, strong) UITextField *text;
@property (nonatomic, strong) UILabel *status;
@property (nonatomic, strong) UILabel *perm;
@end

static const NSInteger kDelaySeconds = 10;

@implementation AppDelegate

- (BOOL)application:(UIApplication *)app
        didFinishLaunchingWithOptions:(NSDictionary *)options {
    self.window = [[UIWindow alloc] initWithFrame:[UIScreen mainScreen].bounds];
    self.window.rootViewController = [[UINavigationController alloc]
        initWithRootViewController:[RootController new]];
    [self.window makeKeyAndVisible];
    UNUserNotificationCenter *center = [UNUserNotificationCenter currentNotificationCenter];
    // Without a delegate iOS drops a notification while this app is on screen:
    // no banner, and no record for Pocket-iOS to read. The test app must show
    // its own banner at once, so a tap always shows the real thing.
    center.delegate = self;
    [center requestAuthorizationWithOptions:(UNAuthorizationOptionAlert |
                                             UNAuthorizationOptionSound |
                                             UNAuthorizationOptionBadge)
                          completionHandler:^(BOOL granted, NSError *error) {}];
    return YES;
}

- (void)userNotificationCenter:(UNUserNotificationCenter *)center
       willPresentNotification:(UNNotification *)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions))completionHandler {
    completionHandler(UNNotificationPresentationOptionBanner |
                      UNNotificationPresentationOptionList |
                      UNNotificationPresentationOptionSound);
}

@end

@implementation RootController

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"Notify Test";
    self.view.backgroundColor = [UIColor systemBackgroundColor];

    self.text = [[UITextField alloc] init];
    self.text.translatesAutoresizingMaskIntoConstraints = NO;
    self.text.borderStyle = UITextBorderStyleRoundedRect;
    self.text.text = @"Ada: are you on";
    self.text.delegate = self;
    [self.view addSubview:self.text];

    UIButton *now = [UIButton buttonWithType:UIButtonTypeSystem];
    [now setTitle:@"Send notification now" forState:UIControlStateNormal];
    [now addTarget:self action:@selector(sendNow) forControlEvents:UIControlEventTouchUpInside];
    now.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:now];

    UIButton *later = [UIButton buttonWithType:UIButtonTypeSystem];
    [later setTitle:@"Send in 10 seconds" forState:UIControlStateNormal];
    [later addTarget:self action:@selector(sendLater) forControlEvents:UIControlEventTouchUpInside];
    later.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:later];

    UIButton *minute = [UIButton buttonWithType:UIButtonTypeSystem];
    [minute setTitle:@"Send in 60 seconds" forState:UIControlStateNormal];
    [minute addTarget:self action:@selector(sendMinute) forControlEvents:UIControlEventTouchUpInside];
    minute.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:minute];

    self.status = [[UILabel alloc] init];
    self.status.numberOfLines = 0;
    self.status.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:self.status];

    self.perm = [[UILabel alloc] init];
    self.perm.numberOfLines = 0;
    self.perm.font = [UIFont preferredFontForTextStyle:UIFontTextStyleFootnote];
    self.perm.textColor = [UIColor secondaryLabelColor];
    self.perm.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:self.perm];

    UILayoutGuide *safe = self.view.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [self.text.topAnchor constraintEqualToAnchor:safe.topAnchor constant:24],
        [self.text.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor constant:16],
        [self.text.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor constant:-16],
        [now.topAnchor constraintEqualToAnchor:self.text.bottomAnchor constant:24],
        [now.centerXAnchor constraintEqualToAnchor:safe.centerXAnchor],
        [later.topAnchor constraintEqualToAnchor:now.bottomAnchor constant:16],
        [later.centerXAnchor constraintEqualToAnchor:safe.centerXAnchor],
        [minute.topAnchor constraintEqualToAnchor:later.bottomAnchor constant:16],
        [minute.centerXAnchor constraintEqualToAnchor:safe.centerXAnchor],
        [self.status.topAnchor constraintEqualToAnchor:minute.bottomAnchor constant:24],
        [self.status.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor constant:16],
        [self.status.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor constant:-16],
        [self.perm.topAnchor constraintEqualToAnchor:self.status.bottomAnchor constant:12],
        [self.perm.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor constant:16],
        [self.perm.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor constant:-16],
    ]];
    [self showPermission];
}

- (void)viewWillAppear:(BOOL)animated {
    [super viewWillAppear:animated];
    [self showPermission];
}

// Say whether iOS will show this app's notifications, so a refused permission
// is not a silent failure.
- (void)showPermission {
    __weak RootController *weak = self;
    [[UNUserNotificationCenter currentNotificationCenter]
        getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
            NSString *text;
            switch (settings.authorizationStatus) {
                case UNAuthorizationStatusAuthorized:
                    text = @"Notifications are on.";
                    break;
                case UNAuthorizationStatusProvisional:
                    text = @"Notifications are quiet. Turn them on in Settings.";
                    break;
                case UNAuthorizationStatusDenied:
                    text = @"Notifications are off. Turn them on in Settings > Notify Test.";
                    break;
                case UNAuthorizationStatusNotDetermined:
                    text = @"Allow notifications when iOS asks.";
                    break;
                default:
                    text = @"Notifications are off.";
                    break;
            }
            dispatch_async(dispatch_get_main_queue(), ^{ weak.perm.text = text; });
        }];
}

- (void)postAfter:(NSInteger)seconds {
    NSString *body = self.text.text.length ? self.text.text : @"Test notification";
    UNMutableNotificationContent *content = [UNMutableNotificationContent new];
    content.title = @"Notify Test";
    content.body = body;
    content.sound = [UNNotificationSound defaultSound];
    UNTimeIntervalNotificationTrigger *trigger =
        [UNTimeIntervalNotificationTrigger triggerWithTimeInterval:MAX(1, seconds) repeats:NO];
    NSString *ident = [NSString stringWithFormat:@"test-%.0f", [[NSDate date] timeIntervalSince1970]];
    UNNotificationRequest *request = [UNNotificationRequest requestWithIdentifier:ident
                                                                         content:content
                                                                         trigger:trigger];
    __weak RootController *weak = self;
    [[UNUserNotificationCenter currentNotificationCenter]
        addNotificationRequest:request
         withCompletionHandler:^(NSError *error) {
            dispatch_async(dispatch_get_main_queue(), ^{
                weak.status.text = error ? error.localizedDescription
                                         : [NSString stringWithFormat:@"Sent in %ld s: %@",
                                                                     (long)seconds, body];
            });
        }];
}

- (void)sendNow { [self postAfter:1]; }
- (void)sendLater { [self postAfter:kDelaySeconds]; }
- (void)sendMinute { [self postAfter:60]; }

- (BOOL)textFieldShouldReturn:(UITextField *)field {
    [field resignFirstResponder];
    return YES;
}

@end

int main(int argc, char *argv[]) {
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass([AppDelegate class]));
    }
}
