use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
