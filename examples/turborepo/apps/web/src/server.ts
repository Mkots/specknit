import { createServer } from "node:http";
import { page } from "./index.ts";

const port = Number(process.env.PORT ?? 3000);

createServer((request, response) => {
  response.setHeader("content-type", "text/html; charset=utf-8");
  response.end(page(request.url ?? "/"));
}).listen(port, "127.0.0.1");
