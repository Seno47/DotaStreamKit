# Tesseract 5.5 embeds this path in a C++ string literal. Keep Windows paths portable.
if(CMAKE_HOST_WIN32 AND DEFINED TESSDATA_PREFIX)
  file(TO_CMAKE_PATH "${TESSDATA_PREFIX}" tessdata_dir)
  set(TESSDATA_PREFIX "${tessdata_dir}" CACHE PATH "Default model directory" FORCE)
endif()
