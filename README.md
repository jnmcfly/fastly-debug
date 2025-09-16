# Fastly Debug Tool

A terminal TUI (Text User Interface) application written in Rust for debugging Fastly cache requests with real-time monitoring capabilities.

## Features

- Interactive terminal interface for entering URLs
- Toggle Fastly debug headers on/off
- **Continuous querying mode** - automatically fetch every 5 seconds
- **Table view** - display results in an organized table format with timestamps
- Display cache statistics including:
  - HTTP status code (color-coded: green=2xx, yellow=3xx, red=4xx+)
  - Response time in milliseconds
  - Cache age
  - X-Cache status (color-coded: green=HIT, yellow=MISS)
  - Cache hits count
  - Server information
  - Timestamps for each request
  - **Debug mode headers** (when Fastly debug headers enabled):
    - X-Served-By: Which Fastly server handled the request
    - Surrogate-Key: Cache invalidation keys (color-coded in cyan)
    - Surrogate-Control: Cache control directives (color-coded in magenta)

## Installation

```bash
cargo build --release
```

## Usage

1. Run the application:
   ```bash
   cargo run
   ```

2. Use the following keyboard controls:
   - Press `i` to edit the URL input field
   - Type your URL (e.g., `https://example.com`)
   - Press `Esc` to exit URL editing mode
   - Press `d` to toggle Fastly debug headers on/off
   - Press `c` to toggle continuous querying mode (every 5 seconds)
   - Press `r` to clear the results history
   - Press `Enter` to manually fetch the URL
   - Press `q` to quit the application

## How it works

The tool makes HTTP requests to the specified URL and analyzes the response headers to extract cache-related information. When the Fastly debug header option is enabled, it adds the `Fastly-Debug: 1` header to the request, which provides additional debugging information from Fastly's CDN.

## Cache Information Displayed

### Standard Mode
- **Status Code**: HTTP response status (color-coded)
- **Response Time**: How long the request took in milliseconds
- **Age**: Age of the cached content in seconds
- **X-Cache**: Cache status (HIT/MISS/etc., color-coded)
- **X-Cache-Hits**: Number of cache hits
- **Server**: Server information

### Debug Mode (when Fastly debug headers enabled)
- **X-Served-By**: Which specific Fastly server handled the request
- **Surrogate-Key**: Cache invalidation keys used by Fastly (cyan)
- **Surrogate-Control**: Cache control directives for surrogate caches (magenta)
- Plus all standard mode information

The debug mode table shows fewer rows (15 vs 20) to accommodate the additional columns.

## Requirements

- Rust 1.70+
- Terminal with color support