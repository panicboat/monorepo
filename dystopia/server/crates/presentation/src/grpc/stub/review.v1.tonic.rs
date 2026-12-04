// @generated
/// Generated client implementations.
pub mod review_service_client {
    #![allow(
        unused_variables,
        dead_code,
        missing_docs,
        clippy::wildcard_imports,
        clippy::let_unit_value,
    )]
    use tonic::codegen::*;
    use tonic::codegen::http::Uri;
    #[derive(Debug, Clone)]
    pub struct ReviewServiceClient<T> {
        inner: tonic::client::Grpc<T>,
    }
    impl ReviewServiceClient<tonic::transport::Channel> {
        /// Attempt to create a new client by connecting to a given endpoint.
        pub async fn connect<D>(dst: D) -> Result<Self, tonic::transport::Error>
        where
            D: TryInto<tonic::transport::Endpoint>,
            D::Error: Into<StdError>,
        {
            let conn = tonic::transport::Endpoint::new(dst)?.connect().await?;
            Ok(Self::new(conn))
        }
    }
    impl<T> ReviewServiceClient<T>
    where
        T: tonic::client::GrpcService<tonic::body::Body>,
        T::Error: Into<StdError>,
        T::ResponseBody: Body<Data = Bytes> + std::marker::Send + 'static,
        <T::ResponseBody as Body>::Error: Into<StdError> + std::marker::Send,
    {
        pub fn new(inner: T) -> Self {
            let inner = tonic::client::Grpc::new(inner);
            Self { inner }
        }
        pub fn with_origin(inner: T, origin: Uri) -> Self {
            let inner = tonic::client::Grpc::with_origin(inner, origin);
            Self { inner }
        }
        pub fn with_interceptor<F>(
            inner: T,
            interceptor: F,
        ) -> ReviewServiceClient<InterceptedService<T, F>>
        where
            F: tonic::service::Interceptor,
            T::ResponseBody: Default,
            T: tonic::codegen::Service<
                http::Request<tonic::body::Body>,
                Response = http::Response<
                    <T as tonic::client::GrpcService<tonic::body::Body>>::ResponseBody,
                >,
            >,
            <T as tonic::codegen::Service<
                http::Request<tonic::body::Body>,
            >>::Error: Into<StdError> + std::marker::Send + std::marker::Sync,
        {
            ReviewServiceClient::new(InterceptedService::new(inner, interceptor))
        }
        /// Compress requests with the given encoding.
        ///
        /// This requires the server to support it otherwise it might respond with an
        /// error.
        #[must_use]
        pub fn send_compressed(mut self, encoding: CompressionEncoding) -> Self {
            self.inner = self.inner.send_compressed(encoding);
            self
        }
        /// Enable decompressing responses.
        #[must_use]
        pub fn accept_compressed(mut self, encoding: CompressionEncoding) -> Self {
            self.inner = self.inner.accept_compressed(encoding);
            self
        }
        /// Limits the maximum size of a decoded message.
        ///
        /// Default: `4MB`
        #[must_use]
        pub fn max_decoding_message_size(mut self, limit: usize) -> Self {
            self.inner = self.inner.max_decoding_message_size(limit);
            self
        }
        /// Limits the maximum size of an encoded message.
        ///
        /// Default: `usize::MAX`
        #[must_use]
        pub fn max_encoding_message_size(mut self, limit: usize) -> Self {
            self.inner = self.inner.max_encoding_message_size(limit);
            self
        }
        pub async fn create_review(
            &mut self,
            request: impl tonic::IntoRequest<super::CreateReviewRequest>,
        ) -> std::result::Result<
            tonic::Response<super::CreateReviewResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/CreateReview",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(GrpcMethod::new("review.v1.ReviewService", "CreateReview"));
            self.inner.unary(req, path, codec).await
        }
        pub async fn get_review(
            &mut self,
            request: impl tonic::IntoRequest<super::GetReviewRequest>,
        ) -> std::result::Result<
            tonic::Response<super::GetReviewResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/GetReview",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(GrpcMethod::new("review.v1.ReviewService", "GetReview"));
            self.inner.unary(req, path, codec).await
        }
        pub async fn update_review_rating(
            &mut self,
            request: impl tonic::IntoRequest<super::UpdateReviewRatingRequest>,
        ) -> std::result::Result<
            tonic::Response<super::UpdateReviewRatingResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/UpdateReviewRating",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(
                    GrpcMethod::new("review.v1.ReviewService", "UpdateReviewRating"),
                );
            self.inner.unary(req, path, codec).await
        }
        pub async fn delete_review(
            &mut self,
            request: impl tonic::IntoRequest<super::DeleteReviewRequest>,
        ) -> std::result::Result<
            tonic::Response<super::DeleteReviewResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/DeleteReview",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(GrpcMethod::new("review.v1.ReviewService", "DeleteReview"));
            self.inner.unary(req, path, codec).await
        }
        pub async fn add_review_event(
            &mut self,
            request: impl tonic::IntoRequest<super::AddReviewEventRequest>,
        ) -> std::result::Result<
            tonic::Response<super::AddReviewEventResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/AddReviewEvent",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(GrpcMethod::new("review.v1.ReviewService", "AddReviewEvent"));
            self.inner.unary(req, path, codec).await
        }
        pub async fn update_review_event(
            &mut self,
            request: impl tonic::IntoRequest<super::UpdateReviewEventRequest>,
        ) -> std::result::Result<
            tonic::Response<super::UpdateReviewEventResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/UpdateReviewEvent",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(GrpcMethod::new("review.v1.ReviewService", "UpdateReviewEvent"));
            self.inner.unary(req, path, codec).await
        }
        pub async fn delete_review_event(
            &mut self,
            request: impl tonic::IntoRequest<super::DeleteReviewEventRequest>,
        ) -> std::result::Result<
            tonic::Response<super::DeleteReviewEventResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/DeleteReviewEvent",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(GrpcMethod::new("review.v1.ReviewService", "DeleteReviewEvent"));
            self.inner.unary(req, path, codec).await
        }
        pub async fn list_reviews_by_target(
            &mut self,
            request: impl tonic::IntoRequest<super::ListReviewsByTargetRequest>,
        ) -> std::result::Result<
            tonic::Response<super::ListReviewsByTargetResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/ListReviewsByTarget",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(
                    GrpcMethod::new("review.v1.ReviewService", "ListReviewsByTarget"),
                );
            self.inner.unary(req, path, codec).await
        }
        pub async fn list_reviews_by_author(
            &mut self,
            request: impl tonic::IntoRequest<super::ListReviewsByAuthorRequest>,
        ) -> std::result::Result<
            tonic::Response<super::ListReviewsByAuthorResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/ListReviewsByAuthor",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(
                    GrpcMethod::new("review.v1.ReviewService", "ListReviewsByAuthor"),
                );
            self.inner.unary(req, path, codec).await
        }
        pub async fn list_my_reviews(
            &mut self,
            request: impl tonic::IntoRequest<super::ListMyReviewsRequest>,
        ) -> std::result::Result<
            tonic::Response<super::ListMyReviewsResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/ListMyReviews",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(GrpcMethod::new("review.v1.ReviewService", "ListMyReviews"));
            self.inner.unary(req, path, codec).await
        }
        pub async fn list_recent_reviews(
            &mut self,
            request: impl tonic::IntoRequest<super::ListRecentReviewsRequest>,
        ) -> std::result::Result<
            tonic::Response<super::ListRecentReviewsResponse>,
            tonic::Status,
        > {
            self.inner
                .ready()
                .await
                .map_err(|e| {
                    tonic::Status::unknown(
                        format!("Service was not ready: {}", e.into()),
                    )
                })?;
            let codec = tonic_prost::ProstCodec::default();
            let path = http::uri::PathAndQuery::from_static(
                "/review.v1.ReviewService/ListRecentReviews",
            );
            let mut req = request.into_request();
            req.extensions_mut()
                .insert(GrpcMethod::new("review.v1.ReviewService", "ListRecentReviews"));
            self.inner.unary(req, path, codec).await
        }
    }
}
/// Generated server implementations.
pub mod review_service_server {
    #![allow(
        unused_variables,
        dead_code,
        missing_docs,
        clippy::wildcard_imports,
        clippy::let_unit_value,
    )]
    use tonic::codegen::*;
    /// Generated trait containing gRPC methods that should be implemented for use with ReviewServiceServer.
    #[async_trait]
    pub trait ReviewService: std::marker::Send + std::marker::Sync + 'static {
        async fn create_review(
            &self,
            request: tonic::Request<super::CreateReviewRequest>,
        ) -> std::result::Result<
            tonic::Response<super::CreateReviewResponse>,
            tonic::Status,
        >;
        async fn get_review(
            &self,
            request: tonic::Request<super::GetReviewRequest>,
        ) -> std::result::Result<
            tonic::Response<super::GetReviewResponse>,
            tonic::Status,
        >;
        async fn update_review_rating(
            &self,
            request: tonic::Request<super::UpdateReviewRatingRequest>,
        ) -> std::result::Result<
            tonic::Response<super::UpdateReviewRatingResponse>,
            tonic::Status,
        >;
        async fn delete_review(
            &self,
            request: tonic::Request<super::DeleteReviewRequest>,
        ) -> std::result::Result<
            tonic::Response<super::DeleteReviewResponse>,
            tonic::Status,
        >;
        async fn add_review_event(
            &self,
            request: tonic::Request<super::AddReviewEventRequest>,
        ) -> std::result::Result<
            tonic::Response<super::AddReviewEventResponse>,
            tonic::Status,
        >;
        async fn update_review_event(
            &self,
            request: tonic::Request<super::UpdateReviewEventRequest>,
        ) -> std::result::Result<
            tonic::Response<super::UpdateReviewEventResponse>,
            tonic::Status,
        >;
        async fn delete_review_event(
            &self,
            request: tonic::Request<super::DeleteReviewEventRequest>,
        ) -> std::result::Result<
            tonic::Response<super::DeleteReviewEventResponse>,
            tonic::Status,
        >;
        async fn list_reviews_by_target(
            &self,
            request: tonic::Request<super::ListReviewsByTargetRequest>,
        ) -> std::result::Result<
            tonic::Response<super::ListReviewsByTargetResponse>,
            tonic::Status,
        >;
        async fn list_reviews_by_author(
            &self,
            request: tonic::Request<super::ListReviewsByAuthorRequest>,
        ) -> std::result::Result<
            tonic::Response<super::ListReviewsByAuthorResponse>,
            tonic::Status,
        >;
        async fn list_my_reviews(
            &self,
            request: tonic::Request<super::ListMyReviewsRequest>,
        ) -> std::result::Result<
            tonic::Response<super::ListMyReviewsResponse>,
            tonic::Status,
        >;
        async fn list_recent_reviews(
            &self,
            request: tonic::Request<super::ListRecentReviewsRequest>,
        ) -> std::result::Result<
            tonic::Response<super::ListRecentReviewsResponse>,
            tonic::Status,
        >;
    }
    #[derive(Debug)]
    pub struct ReviewServiceServer<T> {
        inner: Arc<T>,
        accept_compression_encodings: EnabledCompressionEncodings,
        send_compression_encodings: EnabledCompressionEncodings,
        max_decoding_message_size: Option<usize>,
        max_encoding_message_size: Option<usize>,
    }
    impl<T> ReviewServiceServer<T> {
        pub fn new(inner: T) -> Self {
            Self::from_arc(Arc::new(inner))
        }
        pub fn from_arc(inner: Arc<T>) -> Self {
            Self {
                inner,
                accept_compression_encodings: Default::default(),
                send_compression_encodings: Default::default(),
                max_decoding_message_size: None,
                max_encoding_message_size: None,
            }
        }
        pub fn with_interceptor<F>(
            inner: T,
            interceptor: F,
        ) -> InterceptedService<Self, F>
        where
            F: tonic::service::Interceptor,
        {
            InterceptedService::new(Self::new(inner), interceptor)
        }
        /// Enable decompressing requests with the given encoding.
        #[must_use]
        pub fn accept_compressed(mut self, encoding: CompressionEncoding) -> Self {
            self.accept_compression_encodings.enable(encoding);
            self
        }
        /// Compress responses with the given encoding, if the client supports it.
        #[must_use]
        pub fn send_compressed(mut self, encoding: CompressionEncoding) -> Self {
            self.send_compression_encodings.enable(encoding);
            self
        }
        /// Limits the maximum size of a decoded message.
        ///
        /// Default: `4MB`
        #[must_use]
        pub fn max_decoding_message_size(mut self, limit: usize) -> Self {
            self.max_decoding_message_size = Some(limit);
            self
        }
        /// Limits the maximum size of an encoded message.
        ///
        /// Default: `usize::MAX`
        #[must_use]
        pub fn max_encoding_message_size(mut self, limit: usize) -> Self {
            self.max_encoding_message_size = Some(limit);
            self
        }
    }
    impl<T, B> tonic::codegen::Service<http::Request<B>> for ReviewServiceServer<T>
    where
        T: ReviewService,
        B: Body + std::marker::Send + 'static,
        B::Error: Into<StdError> + std::marker::Send + 'static,
    {
        type Response = http::Response<tonic::body::Body>;
        type Error = std::convert::Infallible;
        type Future = BoxFuture<Self::Response, Self::Error>;
        fn poll_ready(
            &mut self,
            _cx: &mut Context<'_>,
        ) -> Poll<std::result::Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }
        fn call(&mut self, req: http::Request<B>) -> Self::Future {
            match req.uri().path() {
                "/review.v1.ReviewService/CreateReview" => {
                    #[allow(non_camel_case_types)]
                    struct CreateReviewSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::CreateReviewRequest>
                    for CreateReviewSvc<T> {
                        type Response = super::CreateReviewResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::CreateReviewRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::create_review(&inner, request).await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = CreateReviewSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/GetReview" => {
                    #[allow(non_camel_case_types)]
                    struct GetReviewSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::GetReviewRequest>
                    for GetReviewSvc<T> {
                        type Response = super::GetReviewResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::GetReviewRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::get_review(&inner, request).await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = GetReviewSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/UpdateReviewRating" => {
                    #[allow(non_camel_case_types)]
                    struct UpdateReviewRatingSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::UpdateReviewRatingRequest>
                    for UpdateReviewRatingSvc<T> {
                        type Response = super::UpdateReviewRatingResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::UpdateReviewRatingRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::update_review_rating(&inner, request)
                                    .await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = UpdateReviewRatingSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/DeleteReview" => {
                    #[allow(non_camel_case_types)]
                    struct DeleteReviewSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::DeleteReviewRequest>
                    for DeleteReviewSvc<T> {
                        type Response = super::DeleteReviewResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::DeleteReviewRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::delete_review(&inner, request).await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = DeleteReviewSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/AddReviewEvent" => {
                    #[allow(non_camel_case_types)]
                    struct AddReviewEventSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::AddReviewEventRequest>
                    for AddReviewEventSvc<T> {
                        type Response = super::AddReviewEventResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::AddReviewEventRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::add_review_event(&inner, request)
                                    .await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = AddReviewEventSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/UpdateReviewEvent" => {
                    #[allow(non_camel_case_types)]
                    struct UpdateReviewEventSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::UpdateReviewEventRequest>
                    for UpdateReviewEventSvc<T> {
                        type Response = super::UpdateReviewEventResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::UpdateReviewEventRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::update_review_event(&inner, request)
                                    .await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = UpdateReviewEventSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/DeleteReviewEvent" => {
                    #[allow(non_camel_case_types)]
                    struct DeleteReviewEventSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::DeleteReviewEventRequest>
                    for DeleteReviewEventSvc<T> {
                        type Response = super::DeleteReviewEventResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::DeleteReviewEventRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::delete_review_event(&inner, request)
                                    .await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = DeleteReviewEventSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/ListReviewsByTarget" => {
                    #[allow(non_camel_case_types)]
                    struct ListReviewsByTargetSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::ListReviewsByTargetRequest>
                    for ListReviewsByTargetSvc<T> {
                        type Response = super::ListReviewsByTargetResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::ListReviewsByTargetRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::list_reviews_by_target(
                                        &inner,
                                        request,
                                    )
                                    .await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = ListReviewsByTargetSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/ListReviewsByAuthor" => {
                    #[allow(non_camel_case_types)]
                    struct ListReviewsByAuthorSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::ListReviewsByAuthorRequest>
                    for ListReviewsByAuthorSvc<T> {
                        type Response = super::ListReviewsByAuthorResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::ListReviewsByAuthorRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::list_reviews_by_author(
                                        &inner,
                                        request,
                                    )
                                    .await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = ListReviewsByAuthorSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/ListMyReviews" => {
                    #[allow(non_camel_case_types)]
                    struct ListMyReviewsSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::ListMyReviewsRequest>
                    for ListMyReviewsSvc<T> {
                        type Response = super::ListMyReviewsResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::ListMyReviewsRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::list_my_reviews(&inner, request).await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = ListMyReviewsSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                "/review.v1.ReviewService/ListRecentReviews" => {
                    #[allow(non_camel_case_types)]
                    struct ListRecentReviewsSvc<T: ReviewService>(pub Arc<T>);
                    impl<
                        T: ReviewService,
                    > tonic::server::UnaryService<super::ListRecentReviewsRequest>
                    for ListRecentReviewsSvc<T> {
                        type Response = super::ListRecentReviewsResponse;
                        type Future = BoxFuture<
                            tonic::Response<Self::Response>,
                            tonic::Status,
                        >;
                        fn call(
                            &mut self,
                            request: tonic::Request<super::ListRecentReviewsRequest>,
                        ) -> Self::Future {
                            let inner = Arc::clone(&self.0);
                            let fut = async move {
                                <T as ReviewService>::list_recent_reviews(&inner, request)
                                    .await
                            };
                            Box::pin(fut)
                        }
                    }
                    let accept_compression_encodings = self.accept_compression_encodings;
                    let send_compression_encodings = self.send_compression_encodings;
                    let max_decoding_message_size = self.max_decoding_message_size;
                    let max_encoding_message_size = self.max_encoding_message_size;
                    let inner = self.inner.clone();
                    let fut = async move {
                        let method = ListRecentReviewsSvc(inner);
                        let codec = tonic_prost::ProstCodec::default();
                        let mut grpc = tonic::server::Grpc::new(codec)
                            .apply_compression_config(
                                accept_compression_encodings,
                                send_compression_encodings,
                            )
                            .apply_max_message_size_config(
                                max_decoding_message_size,
                                max_encoding_message_size,
                            );
                        let res = grpc.unary(method, req).await;
                        Ok(res)
                    };
                    Box::pin(fut)
                }
                _ => {
                    Box::pin(async move {
                        let mut response = http::Response::new(
                            tonic::body::Body::default(),
                        );
                        let headers = response.headers_mut();
                        headers
                            .insert(
                                tonic::Status::GRPC_STATUS,
                                (tonic::Code::Unimplemented as i32).into(),
                            );
                        headers
                            .insert(
                                http::header::CONTENT_TYPE,
                                tonic::metadata::GRPC_CONTENT_TYPE,
                            );
                        Ok(response)
                    })
                }
            }
        }
    }
    impl<T> Clone for ReviewServiceServer<T> {
        fn clone(&self) -> Self {
            let inner = self.inner.clone();
            Self {
                inner,
                accept_compression_encodings: self.accept_compression_encodings,
                send_compression_encodings: self.send_compression_encodings,
                max_decoding_message_size: self.max_decoding_message_size,
                max_encoding_message_size: self.max_encoding_message_size,
            }
        }
    }
    /// Generated gRPC service name
    pub const SERVICE_NAME: &str = "review.v1.ReviewService";
    impl<T> tonic::server::NamedService for ReviewServiceServer<T> {
        const NAME: &'static str = SERVICE_NAME;
    }
}
