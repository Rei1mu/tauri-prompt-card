const http = require('http');

const testPaths = ['/test', '/api/tags', '/api/tag_library', '/api/character_cards', '/'];

testPaths.forEach(path => {
  const options = {
    hostname: '127.0.0.1',
    port: 4174,
    path: path,
    method: 'GET',
    headers: {
      'Accept': 'application/json'
    }
  };

  const req = http.request(options, (res) => {
    console.log(`Path: ${path}, Status: ${res.statusCode}`);
  });

  req.on('error', (e) => {
    console.error(`Path: ${path}, Error: ${e.message}`);
  });

  req.end();
});