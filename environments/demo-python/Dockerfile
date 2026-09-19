FROM python:3.12-slim
RUN useradd -m arena && mkdir -p /workspace && chown arena:arena /workspace
USER arena
WORKDIR /workspace
RUN pip install --no-cache-dir pytest==8.3.4
CMD ["sleep", "infinity"]
