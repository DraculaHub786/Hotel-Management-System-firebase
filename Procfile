web: FLASK_ENV=${FLASK_ENV:-production} PROTOCOL_BUFFERS_PYTHON_IMPLEMENTATION=python gunicorn -w ${WEB_CONCURRENCY:-4} -k gthread app:app
