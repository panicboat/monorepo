import { createClient, type Transport } from "@connectrpc/connect";
import { createGrpcTransport } from "@connectrpc/connect-node";
import { serviceUrl, type ServiceName } from "@/lib/grpc-endpoints";
import { traceContextInterceptor } from "@/lib/otel-interceptor";
import { IdentityService } from "@/stub/identity/v1/service_pb";
import { MediaService } from "@/stub/media/v1/media_service_pb";
import { PostService } from "@/stub/post/v1/post_service_pb";
import { LikeService } from "@/stub/post/v1/like_service_pb";
import { CommentService } from "@/stub/post/v1/comment_service_pb";
import { FollowService as SocialFollowService } from "@/stub/social/v1/follow_service_pb";
import { BlockService as SocialBlockService } from "@/stub/social/v1/block_service_pb";
import { FeedService } from "@/stub/feed/v1/feed_service_pb";
import { ProfileService } from "@/stub/profile/v1/service_pb";
import { NotificationService } from "@/stub/notifications/v1/notification_service_pb";
import { BookmarkService } from "@/stub/bookmarks/v1/bookmark_service_pb";
import { ReportService } from "@/stub/report/v1/report_service_pb";
import { KarteService } from "@/stub/karte/v1/service_pb";
import { ReviewService } from "@/stub/review/v1/service_pb";
import { DiscoveryService } from "@/stub/discovery/v1/discovery_service_pb";
import { MessagingService } from "@/stub/messaging/v1/messaging_service_pb";
import { FootprintsService } from "@/stub/footprints/v1/footprints_service_pb";
import { ScheduleService } from "@/stub/schedule/v1/schedule_service_pb";

const transports = new Map<string, Transport>();

export function transportFor(
  service: ServiceName,
  env: NodeJS.ProcessEnv = process.env,
): Transport {
  const baseUrl = serviceUrl(service, env);
  let transport = transports.get(baseUrl);
  if (!transport) {
    transport = createGrpcTransport({
      baseUrl,
      interceptors: [traceContextInterceptor],
    });
    transports.set(baseUrl, transport);
  }
  return transport;
}

export const identityClient = createClient(
  IdentityService,
  transportFor("identity"),
);

export const mediaClient = createClient(MediaService, transportFor("media"));

export const postClient = createClient(PostService, transportFor("post"));
export const likeClient = createClient(LikeService, transportFor("post"));
export const commentClient = createClient(CommentService, transportFor("post"));

export const socialFollowClient = createClient(
  SocialFollowService,
  transportFor("social"),
);
export const socialBlockClient = createClient(
  SocialBlockService,
  transportFor("social"),
);

export const feedClient = createClient(FeedService, transportFor("feed"));

export const profileClient = createClient(
  ProfileService,
  transportFor("profile"),
);

export const notificationClient = createClient(
  NotificationService,
  transportFor("notifications"),
);

export const bookmarkClient = createClient(
  BookmarkService,
  transportFor("bookmarks"),
);

export const reportClient = createClient(ReportService, transportFor("report"));

export const discoveryClient = createClient(
  DiscoveryService,
  transportFor("discovery"),
);

export const messagingClient = createClient(
  MessagingService,
  transportFor("messaging"),
);

export const footprintsClient = createClient(
  FootprintsService,
  transportFor("footprints"),
);

export const karteClient = createClient(KarteService, transportFor("karte"));

export const reviewClient = createClient(ReviewService, transportFor("review"));

export const scheduleClient = createClient(
  ScheduleService,
  transportFor("schedule"),
);
