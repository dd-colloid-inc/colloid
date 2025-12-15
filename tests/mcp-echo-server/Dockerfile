# MCP Echo Server - Simple test server for container runtime
FROM python:3.11-slim

WORKDIR /app

# Copy the server script
COPY server.py /app/server.py

# Make it executable
RUN chmod +x /app/server.py

# Run the server (stdio mode)
ENTRYPOINT ["python3", "-u", "/app/server.py"]
