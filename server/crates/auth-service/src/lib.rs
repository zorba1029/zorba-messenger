//! Authentication service for phone-based OTP authentication and JWT token management

pub mod db;
pub mod jwt;
pub mod models;
pub mod otp;
pub mod password;
pub mod routes;
pub mod service;

pub use service::AuthService;
