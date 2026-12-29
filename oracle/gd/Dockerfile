# The PHP oracle with the GD extension, for the recorder cropperjs_images.php.
# It is an image of its own: the other recorders do not have GD loaded.
FROM php:8.4.27-cli-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends libjpeg-dev libpng-dev libwebp-dev libavif-dev \
    && docker-php-ext-configure gd --with-jpeg --with-webp --with-avif \
    && docker-php-ext-install gd \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /work
ENTRYPOINT ["php", "-d", "display_errors=stderr"]
