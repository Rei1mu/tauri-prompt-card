const http = require('http');

const options = {
  hostname: '127.0.0.1',
  port: 4174,
  path: '/api/tags',
  method: 'GET',
  headers: {
    'Accept': 'application/json'
  }
};

const req = http.request(options, (res) => {
  console.log(`Status: ${res.statusCode}`);
  console.log(`Headers: ${JSON.stringify(res.headers, null, 2)}`);
  
  let body = '';
  res.on('data', (chunk) => {
    body += chunk;
  });
  
  res.on('end', () => {
    console.log(`Body length: ${body.length}`);
    console.log(`Body preview: ${body.substring(0, 200)}...`);
  });
});

req.on('error', (e) => {
  console.error(`Problem with request: ${e.message}`);
});

console.log('Sending request to:', options.path);
req.end();