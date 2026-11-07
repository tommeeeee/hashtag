// Bind MEDIA to the private R2 bucket. Never enable bucket-wide public access.
export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    if (!['GET', 'HEAD'].includes(request.method)) return new Response('Method not allowed', {status: 405});
    const key = url.pathname.slice(1);
    if (!/^public\/profiles\/[a-f0-9-]{36}\/[a-f0-9-]{36}\/(thumb|card|hero)\.jpeg$/.test(key)) {
      return new Response('Not found', {status: 404});
    }
    url.search = '';
    const cacheKey = new Request(url.toString(), {method: 'GET'});
    const cached = await caches.default.match(cacheKey);
    if (cached) return request.method === 'HEAD' ? new Response(null, {headers: cached.headers}) : cached;
    const object = await env.MEDIA.get(key);
    if (!object) return new Response('Not found', {status: 404});
    const headers = new Headers();
    object.writeHttpMetadata(headers);
    headers.set('ETag', object.httpEtag);
    headers.set('Content-Type', 'image/jpeg');
    headers.set('Cache-Control', 'public, max-age=31536000, immutable');
    headers.set('X-Content-Type-Options', 'nosniff');
    headers.set('Access-Control-Allow-Origin', '*');
    const response = new Response(object.body, {headers});
    ctx.waitUntil(caches.default.put(cacheKey, response.clone()));
    return request.method === 'HEAD' ? new Response(null, {headers}) : response;
  },
};
